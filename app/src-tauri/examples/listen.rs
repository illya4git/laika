//! Transcribes the real microphone and system audio in a Windows console.
//!
//! listen.exe SECONDS URL MODEL LANGUAGE

#[path = "../src/audio.rs"]
mod audio;

use std::{env, error::Error, sync::Arc, time::Duration};

use laika_core::{
    live::{self, Event, LiveConfig, Mode},
    stt::{Language, SttClient, SttConfig, SAMPLE_RATE},
    Speaker,
};
use tokio::{sync::mpsc, time::sleep};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [seconds, url, model, language] = args.as_slice() else {
        return Err("usage: listen SECONDS URL MODEL LANGUAGE".into());
    };
    let seconds: u64 = seconds.parse()?;
    let language: Language = serde_json::from_value(language.as_str().into())?;
    let client = SttClient::new(SttConfig {
        base_url: url.clone(),
        model: model.clone(),
        api_key: String::new(),
    })?;
    let (events, mut received) = mpsc::unbounded_channel();
    for speaker in [Speaker::Me, Speaker::Others] {
        let (capture, mut captured) =
            audio::start(speaker, Arc::default(), |e| println!("error: {e}"));
        let (sender, input) = mpsc::channel(500);
        // Passes audio through while measuring it.
        tokio::spawn(async move {
            let (mut count, mut peak) = (0, 0);
            while let Some(samples) = captured.recv().await {
                count += samples.len();
                peak = samples.iter().fold(peak, |p, s| p.max(s.unsigned_abs()));
                if sender.send(samples).await.is_err() {
                    break;
                }
            }
            let heard = count as f32 / SAMPLE_RATE as f32;
            println!("{speaker:?}: {heard:.2}s of audio, peak level {peak}");
        });
        tokio::spawn(async move {
            sleep(Duration::from_secs(seconds)).await;
            drop(capture);
        });
        let config = LiveConfig {
            speaker,
            mode: Mode::WordByWord,
            refresh: Duration::from_secs(1),
        };
        let client = client.clone();
        tokio::spawn(live::run(config, input, events.clone(), move |samples| {
            let client = client.clone();
            async move { client.transcribe(&samples, language).await }
        }));
    }
    drop(events);
    while let Some(event) = received.recv().await {
        match event {
            Event::Phrase {
                speaker,
                end_ms,
                stable,
                tentative,
                done,
                ..
            } => println!(
                "{:5.1}s {speaker:?} {stable} [{tentative}]{}",
                end_ms as f32 / 1000.0,
                if done { " done" } else { "" }
            ),
            Event::Error { speaker, message } => println!("{speaker:?} error: {message}"),
        }
    }
    Ok(())
}
