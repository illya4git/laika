// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod overlay;
mod settings;

use std::{fs, path::PathBuf, sync::Mutex, time::Duration};

use laika_core::{
    chat::{self, Account, Chat, ChatConfig, ChatEvent, Provider},
    live::{self, Event, LiveConfig},
    stt::SttClient,
    Speaker,
};
use settings::{ChatSettings, Settings};
use tauri::{async_runtime, ipc::Channel, AppHandle, Manager, State};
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

fn chat_config(app: &AppHandle, settings: ChatSettings) -> Result<ChatConfig, String> {
    let folder = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let (folder, program) = match settings.provider {
        Provider::Claude => (folder.join("chat"), settings.claude),
        Provider::Antigravity => (folder.join("antigravity"), settings.antigravity),
    };
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(ChatConfig {
        provider: settings.provider,
        command: program.command,
        model: program.model,
        effort: program.effort,
        prompt: settings.prompt,
        tools: settings.tools,
        context: settings.context,
        folder,
    })
}

#[tauri::command]
async fn check_chat(app: AppHandle, settings: ChatSettings) -> Result<Account, String> {
    let config = chat_config(&app, settings)?;
    chat::check(&config).await.map_err(|e| e.to_string())
}

/// Sends a chat message, returning when the answer is complete.
///
/// `fresh` starts a new conversation. After a failure or `stop_chat` the old
/// one is gone, so the next message has to be fresh.
#[tauri::command]
async fn ask(
    app: AppHandle,
    state: State<'_, ChatState>,
    settings: ChatSettings,
    message: String,
    fresh: bool,
    events: Channel<ChatEvent>,
) -> Result<(), String> {
    let mut slot = state.chat.lock().await;
    if fresh {
        *slot = None;
        let config = chat_config(&app, settings)?;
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
            overlay::place,
            overlay::expand,
            overlay::set_extra,
            overlay::collapse,
            overlay::drag,
            overlay::quit,
            overlay::set_hotkey,
            overlay::set_hidden_from_capture
        ])
        .setup(|app| Ok(overlay::show(app)?))
        .on_window_event(overlay::on_window_event)
        .run(tauri::generate_context!())
        .expect("failed to start Laika");
}
