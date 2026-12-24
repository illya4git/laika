// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod settings;

use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use laika_core::{
    chat::{self, Account, Chat, ChatConfig, ChatEvent},
    live::{self, Event, LiveConfig},
    stt::SttClient,
    Speaker,
};
use serde::Deserialize;
use settings::{ChatSettings, Settings};
use tauri::{async_runtime, ipc::Channel, AppHandle, Manager, State};
use tokio::sync::{mpsc::unbounded_channel, Mutex as AsyncMutex, Notify};

/// The running captures. Dropping them ends the session.
#[derive(Default)]
struct Session(Mutex<Vec<audio::Capture>>);

/// Which streams the user has muted, whether or not a session is running.
#[derive(Default)]
struct Mutes {
    me: Arc<AtomicBool>,
    others: Arc<AtomicBool>,
}

#[derive(Deserialize)]
struct Muted {
    me: bool,
    others: bool,
}

impl Mutes {
    fn set(&self, muted: &Muted) {
        self.me.store(muted.me, Ordering::Relaxed);
        self.others.store(muted.others, Ordering::Relaxed);
    }

    fn of(&self, speaker: Speaker) -> Arc<AtomicBool> {
        match speaker {
            Speaker::Me => self.me.clone(),
            Speaker::Others => self.others.clone(),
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

/// Transcribes until `stop` is called, returning once the last words are in.
#[tauri::command]
async fn start(
    session: State<'_, Session>,
    mutes: State<'_, Mutes>,
    settings: Settings,
    muted: Muted,
    events: Channel<Event>,
) -> Result<(), String> {
    let client = SttClient::new(settings.stt()).map_err(|e| e.to_string())?;
    let (sender, mut receiver) = unbounded_channel();
    {
        let mut captures = session.0.lock().unwrap();
        if !captures.is_empty() {
            return Err("already listening".into());
        }
        mutes.set(&muted);
        for speaker in [Speaker::Me, Speaker::Others] {
            let errors = sender.clone();
            let (capture, samples) = audio::start(speaker, mutes.of(speaker), move |message| {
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
fn set_muted(mutes: State<Mutes>, muted: Muted) {
    mutes.set(&muted);
}

#[tauri::command]
fn stop(session: State<Session>) {
    session.0.lock().unwrap().clear();
}

fn chat_config(app: &AppHandle, settings: ChatSettings) -> Result<ChatConfig, String> {
    let folder = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let folder = folder.join("chat");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(ChatConfig {
        command: settings.command,
        model: settings.model,
        effort: settings.effort,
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
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Session::default())
        .manage(Mutes::default())
        .manage(ChatState::default())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            start,
            stop,
            set_muted,
            check_chat,
            ask,
            stop_chat
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Laika");
}
