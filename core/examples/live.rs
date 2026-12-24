//! Plays WAV files at real speed through the live transcription engine.
//!
//! cargo run --example live -- URL MODEL LANGUAGE words|phrases ME.wav [OTHERS.wav]
//!
//! Finished phrases go to stdout as `speaker<TAB>text`; progress and delays go
//! to stderr. Set LAIKA_API_KEY if the server needs a key.

use std::{env, error::Error, time::Duration};

use laika_core::{
    live::{self, Event, LiveConfig, Mode},
    stt::{Language, SttClient, SttConfig, SAMPLE_RATE},
    Speaker,
};
use tokio::{
    sync::mpsc,
    time::{interval, Instant},
};

const CHUNK: Duration = Duration::from_millis(100);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [url, model, language, mode, files @ ..] = args.as_slice() else {
        return Err("usage: live URL MODEL LANGUAGE words|phrases ME.wav [OTHERS.wav]".into());
    };
    let language: Language = serde_json::from_value(language.as_str().into())?;
    let mode = match mode.as_str() {
        "words" => Mode::WordByWord,
        "phrases" => Mode::PhraseByPhrase,
        other => return Err(format!("unknown mode: {other}").into()),
    };
    let client = SttClient::new(SttConfig {
        base_url: url.clone(),
        model: model.clone(),
        api_key: env::var("LAIKA_API_KEY").unwrap_or_default(),
    })?;

    let (events, mut received) = mpsc::unbounded_channel();
    let start = Instant::now();
    for (file, speaker) in files.iter().zip([Speaker::Me, Speaker::Others]) {
        let mut wav = hound::WavReader::open(file)?;
        if wav.spec().sample_rate != SAMPLE_RATE || wav.spec().channels != 1 {
            return Err(format!("{file}: need mono 16 kHz audio").into());
        }
        let samples = wav.samples::<i16>().collect::<Result<Vec<_>, _>>()?;
        let (audio, input) = mpsc::channel(100);
        tokio::spawn(async move {
            let mut tick = interval(CHUNK);
            tick.tick().await;
            for chunk in samples.chunks(SAMPLE_RATE as usize / 10) {
                tick.tick().await;
                if audio.send(chunk.to_vec()).await.is_err() {
                    return;
                }
            }
        });
        let config = LiveConfig {
            speaker,
            mode,
            refresh: Duration::from_secs(1),
        };
        let client = client.clone();
        tokio::spawn(live::run(config, input, events.clone(), move |samples| {
            let client = client.clone();
            async move { client.transcribe(&samples, language).await }
        }));
    }
    drop(events);

    // How far the text trails the audio it covers.
    let (mut live_lag, mut final_lag) = (Vec::new(), Vec::new());
    while let Some(event) = received.recv().await {
        match event {
            Event::Phrase {
                speaker,
                phrase,
                end_ms,
                stable,
                tentative,
                done,
                ..
            } => {
                let now = start.elapsed().as_secs_f32();
                let lag = now - end_ms as f32 / 1000.0;
                eprintln!("{now:6.1}s {speaker:?} #{phrase} {stable} [{tentative}]");
                if done {
                    println!("{speaker:?}\t{stable}");
                    final_lag.push(lag);
                } else {
                    live_lag.push(lag);
                }
            }
            Event::Error { speaker, message } => eprintln!("{speaker:?} error: {message}"),
        }
    }
    for (name, mut lags) in [("live", live_lag), ("final", final_lag)] {
        lags.sort_by(f32::total_cmp);
        if let Some(worst) = lags.last() {
            let median = lags[lags.len() / 2];
            eprintln!(
                "{name} text delay: median {median:.2}s, worst {worst:.2}s (n={})",
                lags.len()
            );
        }
    }
    Ok(())
}
