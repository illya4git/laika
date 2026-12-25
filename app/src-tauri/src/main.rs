// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod overlay;
mod screenshot;
mod settings;

use std::{borrow::Cow, fs, path::PathBuf, sync::Mutex, time::Duration};

use laika_core::{
    chat::{self, Account, Chat, ChatConfig, ChatEvent, Provider},
    files::{File, Files},
    live::{self, Event, LiveConfig},
    stt::SttClient,
    Speaker,
};
use percent_encoding::percent_decode_str;
use settings::{ChatSettings, Settings};
use tauri::{
    async_runtime,
    ipc::{Channel, InvokeBody, Request},
    AppHandle, Manager, RunEvent, State,
};
use tokio::sync::{mpsc::unbounded_channel, Mutex as AsyncMutex, Notify};

/// What's being captured now. Dropping a capture ends its stream.
#[derive(Default)]
struct Captures {
    me: Mutex<Option<audio::Capture>>,
    others: Mutex<Option<audio::Capture>>,
}

impl Captures {
    fn of(&self, speaker: Speaker) -> &Mutex<Option<audio::Capture>> {
        match speaker {
            Speaker::Me => &self.me,
            Speaker::Others => &self.others,
        }
    }
}

#[derive(Default)]
struct ChatState {
    chat: AsyncMutex<Option<Chat>>,
    stop: Notify,
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(folder.join("settings.json"))
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Result<Settings, String> {
    let path = settings_path(&app)?;
    Settings::load(&path).map_err(|e| format!("can't read {}: {e}", path.display()))
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let path = settings_path(&app)?;
    settings
        .save(&path)
        .map_err(|e| format!("can't save {}: {e}", path.display()))
}

/// Transcribes one side of the call until `mute` or another `listen` for the
/// same side, returning once its last words are in.
#[tauri::command]
async fn listen(
    captures: State<'_, Captures>,
    settings: Settings,
    speaker: Speaker,
    events: Channel<Event>,
) -> Result<(), String> {
    let client = SttClient::new(settings.stt()).map_err(|e| e.to_string())?;
    let (sender, mut receiver) = unbounded_channel();
    let errors = sender.clone();
    let (capture, samples) = audio::start(speaker, move |message| {
        let _ = errors.send(Event::Error { speaker, message });
    });
    *captures.of(speaker).lock().unwrap() = Some(capture);
    let config = LiveConfig {
        speaker,
        mode: settings.mode,
        refresh: Duration::from_millis(settings.refresh_ms),
    };
    let language = settings.language;
    let transcribe = move |samples: Vec<i16>| {
        let client = client.clone();
        async move { client.transcribe(&samples, language).await }
    };
    async_runtime::spawn(live::run(config, samples, sender, transcribe));
    while let Some(event) = receiver.recv().await {
        let _ = events.send(event);
    }
    Ok(())
}

/// Releases the device. Words already spoken still arrive.
#[tauri::command]
fn mute(captures: State<Captures>, speaker: Speaker) {
    captures.of(speaker).lock().unwrap().take();
}

fn chat_config(settings: ChatSettings, folder: PathBuf) -> ChatConfig {
    let program = match settings.provider {
        Provider::Claude => settings.claude,
        Provider::Antigravity => settings.antigravity,
    };
    ChatConfig {
        provider: settings.provider,
        command: program.command,
        model: program.model,
        effort: program.effort,
        prompt: settings.prompt,
        all_tools: settings.all_tools,
        folder,
    }
}

/// Copies one file for the AI, and returns all of them.
#[tauri::command(async)]
fn add_file(files: State<Mutex<Files>>, path: PathBuf) -> Result<Vec<File>, String> {
    let mut files = files.lock().unwrap();
    files
        .add(&path)
        .map_err(|e| format!("can't add {}: {e}", path.display()))?;
    Ok(files.list().to_vec())
}

/// Removes the copy of one file, and returns the others.
#[tauri::command(async)]
fn remove_file(files: State<Mutex<Files>>, name: String) -> Result<Vec<File>, String> {
    let mut files = files.lock().unwrap();
    files
        .remove(&name)
        .map_err(|e| format!("can't remove {name}: {e}"))?;
    Ok(files.list().to_vec())
}

/// Saves a file for one question, and returns its path inside the AI's folder.
/// The body is the file's contents, and the `name` header its encoded name.
#[tauri::command(async)]
fn attach(files: State<Mutex<Files>>, request: Request) -> Result<String, String> {
    let name = request.headers().get("name").map(|n| n.as_bytes());
    let name = std::str::from_utf8(name.unwrap_or_default()).map_err(|e| e.to_string())?;
    let name = percent_decode_str(name).decode_utf8_lossy();
    let contents = match request.body() {
        InvokeBody::Raw(contents) => Cow::Borrowed(contents),
        // Tauri falls back to this if its faster way of sending bytes fails.
        InvokeBody::Json(contents) => {
            Cow::Owned(serde_json::from_value(contents.clone()).map_err(|e| e.to_string())?)
        }
    };
    let mut files = files.lock().unwrap();
    files
        .attach(&name, &contents)
        .map_err(|e| format!("can't attach {name}: {e}"))
}

#[tauri::command(async)]
fn detach(files: State<Mutex<Files>>, path: String) -> Result<(), String> {
    let mut files = files.lock().unwrap();
    files
        .detach(&path)
        .map_err(|e| format!("can't remove {path}: {e}"))
}

#[tauri::command(async)]
fn list_files(files: State<Mutex<Files>>) -> Vec<File> {
    files.lock().unwrap().list().to_vec()
}

#[tauri::command]
async fn check_chat(app: AppHandle, settings: ChatSettings) -> Result<Account, String> {
    let folder = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let folder = folder.join("check");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let config = chat_config(settings, folder);
    chat::check(&config).await.map_err(|e| e.to_string())
}

/// Sends a chat message, returning when the answer is complete.
///
/// `fresh` starts a new conversation. After a failure or `stop_chat` the old
/// one is gone, so the next message has to be fresh.
#[tauri::command]
async fn ask(
    files: State<'_, Mutex<Files>>,
    state: State<'_, ChatState>,
    settings: ChatSettings,
    message: String,
    fresh: bool,
    events: Channel<ChatEvent>,
) -> Result<(), String> {
    let mut slot = state.chat.lock().await;
    if fresh {
        *slot = None;
        let folder = files.lock().unwrap().folder().to_owned();
        let config = chat_config(settings, folder);
        *slot = Some(Chat::start(&config).map_err(|e| e.to_string())?);
    }
    let chat = slot.as_mut().ok_or("this chat has ended")?;
    let result = tokio::select! {
        result = chat.ask(&message, |event| { let _ = events.send(event); }) => {
            result.map_err(|e| e.to_string())
        }
        () = state.stop.notified() => Err("stopped".into()),
    };
    if result.is_err() {
        *slot = None;
    }
    result
}

#[tauri::command]
fn stop_chat(state: State<ChatState>) {
    state.stop.notify_waiters();
}

fn main() {
    overlay::prepare();
    tauri::Builder::default()
        // First, so that a second Laika quits before it does anything else.
        .plugin(overlay::single_instance())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(overlay::hotkeys())
        .manage(Captures::default())
        .manage(ChatState::default())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            listen,
            mute,
            check_chat,
            ask,
            stop_chat,
            add_file,
            remove_file,
            list_files,
            attach,
            detach,
            screenshot::screenshot,
            overlay::place,
            overlay::expand,
            overlay::set_extra,
            overlay::collapse,
            overlay::drag,
            overlay::quit,
            overlay::set_hotkeys,
            overlay::set_hidden_from_capture
        ])
        .setup(|app| {
            let folder = app.path().app_local_data_dir()?.join("chat");
            app.manage(Mutex::new(Files::new(folder)?));
            Ok(overlay::show(app)?)
        })
        .on_window_event(overlay::on_window_event)
        .build(tauri::generate_context!())
        .expect("failed to start Laika")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                // What can't be removed now goes at the next start.
                let _ = app.state::<Mutex<Files>>().lock().unwrap().clear();
            }
        });
}
