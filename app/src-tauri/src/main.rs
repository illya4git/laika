// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod settings;

use std::{path::PathBuf, sync::Mutex, time::Duration};

use laika_core::{
    live::{self, Event, LiveConfig},
    stt::SttClient,
    Speaker,
};
use settings::Settings;
use tauri::{async_runtime, ipc::Channel, AppHandle, Manager, State};
use tokio::sync::mpsc::unbounded_channel;

/// The running captures. Dropping them ends the session.
#[derive(Default)]
struct Session(Mutex<Vec<audio::Capture>>);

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

fn main() {
    tauri::Builder::default()
        .manage(Session::default())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            start,
            stop
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Laika");
}
