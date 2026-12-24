//! Sends a mono 16 kHz 16-bit WAV file through Laika's STT client.
//!
//! cargo run --example transcribe -- URL MODEL FILE [auto|uk|ru|en]
//!
//! Set LAIKA_API_KEY if the server needs a key.

use std::{env, error::Error, time::Instant};

use laika_core::stt::{Language, SttClient, SttConfig, SAMPLE_RATE};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (url, model, file, language) = match args.as_slice() {
        [url, model, file] => (url, model, file, "auto"),
        [url, model, file, language] => (url, model, file, language.as_str()),
        _ => return Err("usage: transcribe URL MODEL FILE [auto|uk|ru|en]".into()),
    };
    let language = match language {
        "auto" => Language::Auto,
        "uk" => Language::Ukrainian,
        "ru" => Language::Russian,
        "en" => Language::English,
        other => return Err(format!("unknown language: {other}").into()),
    };

    let mut wav = hound::WavReader::open(file)?;
    let spec = wav.spec();
    if (spec.channels, spec.sample_rate, spec.bits_per_sample) != (1, SAMPLE_RATE, 16) {
        return Err(format!("need mono 16 kHz 16-bit audio, got {spec:?}").into());
    }
    let samples = wav.samples::<i16>().collect::<Result<Vec<_>, _>>()?;

    let client = SttClient::new(SttConfig {
        base_url: url.clone(),
        model: model.clone(),
        api_key: env::var("LAIKA_API_KEY").unwrap_or_default(),
    })?;
    let start = Instant::now();
    println!("{}", client.transcribe(&samples, language).await?);
    eprintln!("{:.2}s", start.elapsed().as_secs_f32());
    Ok(())
}
