// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod settings;

use std::{fs, path::PathBuf, sync::Mutex, time::Duration};

use laika_core::{
    chat::{Chat, ChatConfig, ChatEvent},
    live::{self, Event, LiveConfig},
    stt::SttClient,
    Speaker,
};
use settings::{ChatSettings, Settings};
use tauri::{async_runtime, ipc::Channel, AppHandle, Manager, State};
use tokio::sync::{mpsc::unbounded_channel, Mutex as AsyncMutex, Notify};

/// The running captures. Dropping them ends the session.
#[derive(Default)]
struct Session(Mutex<Vec<audio::Capture>>);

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

/// Transcribes until `stop` is called, returning once the last words are in.
#[tauri::command]
async fn start(
    session: State<'_, Session>,
    settings: Settings,
    events: Channel<Event>,
) -> Result<(), String> {
    let client = SttClient::new(settings.stt()).map_err(|e| e.to_string())?;
    let (sender, mut receiver) = unbounded_channel();
    {
        let mut captures = session.0.lock().unwrap();
        if !captures.is_empty() {
            return Err("already listening".into());
        }
        for speaker in [Speaker::Me, Speaker::Others] {
            let errors = sender.clone();
            let (capture, samples) = audio::start(speaker, move |message| {
                let _ = errors.send(Event::Error { speaker, message });
            });
            captures.push(capture);
            let config = LiveConfig {
                speaker,
                mode: settings.mode,
                refresh: Duration::from_millis(settings.refresh_ms),
            };
            let (client, language) = (client.clone(), settings.language);
            let transcribe = move |samples: Vec<i16>| {
                let client = client.clone();
                async move { client.transcribe(&samples, language).await }
            };
            async_runtime::spawn(live::run(config, samples, sender.clone(), transcribe));
        }
    }
    drop(sender);
    while let Some(event) = receiver.recv().await {
        let _ = events.send(event);
    }
    Ok(())
}

#[tauri::command]
fn stop(session: State<Session>) {
    session.0.lock().unwrap().clear();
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
        let folder = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
        let folder = folder.join("chat");
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let config = ChatConfig {
            command: settings.command,
            model: settings.model,
            prompt: settings.prompt,
            tools: settings.tools,
            context: settings.context,
            folder,
        };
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
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Session::default())
        .manage(ChatState::default())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            start,
            stop,
            ask,
            stop_chat
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Laika");
}
