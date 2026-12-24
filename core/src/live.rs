//! Turns one live audio stream into transcript events.

use std::{collections::VecDeque, future::Future, pin::Pin, time::Duration};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{Receiver, UnboundedSender};

use crate::{
    agreement::Agreement,
    phrases::{Phrase, PhraseSplitter},
    stt::{SttError, SAMPLE_RATE},
    Speaker,
};

/// Models guess wildly, even in the wrong language, from less audio than this.
const FIRST_PASS: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Text appears while a phrase is still being spoken.
    #[default]
    WordByWord,
    /// Each phrase appears once, after a pause. One request per phrase.
    PhraseByPhrase,
}

#[derive(Debug, Clone, Copy)]
pub struct LiveConfig {
    pub speaker: Speaker,
    pub mode: Mode,
    /// How much new audio to wait for between word-by-word passes. Slower
    /// servers refresh less often: passes never overlap within a stream.
    pub refresh: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    /// The new text of a phrase, replacing earlier updates with the same number.
    /// A finished phrase with no text should be removed.
    Phrase {
        speaker: Speaker,
        phrase: u64,
        /// The part of the stream this text covers.
        start_ms: u64,
        end_ms: u64,
        stable: String,
        tentative: String,
        done: bool,
    },
    Error {
        speaker: Speaker,
        message: String,
    },
}

struct Job<'a> {
    phrase: u64,
    start: u64,
    end: u64,
    last: bool,
    result: Pin<Box<dyn Future<Output = Result<String, SttError>> + Send + 'a>>,
}

struct Finished {
    phrase: u64,
    audio: Phrase,
    words: Agreement,
}

/// Runs until `audio` closes and everything heard has been transcribed.
pub async fn run<F, R>(
    config: LiveConfig,
    audio: Receiver<Vec<i16>>,
    events: UnboundedSender<Event>,
    transcribe: F,
) where
    F: Fn(Vec<i16>) -> R + Send + Sync,
    R: Future<Output = Result<String, SttError>> + Send,
{
    run_with(PhraseSplitter::default(), config, audio, events, transcribe).await;
}

async fn run_with<F, R>(
    mut splitter: PhraseSplitter,
    config: LiveConfig,
    mut audio: Receiver<Vec<i16>>,
    events: UnboundedSender<Event>,
    transcribe: F,
) where
    F: Fn(Vec<i16>) -> R + Send + Sync,
    R: Future<Output = Result<String, SttError>> + Send,
{
    let speaker = config.speaker;
    let samples = |d: Duration| d.as_millis() as u64 * u64::from(SAMPLE_RATE) / 1000;
    let refresh = samples(config.refresh);
    let mut finished: VecDeque<Finished> = VecDeque::new();
    // The phrase being spoken: its number, settled words and the audio already sent.
    let mut current = 0;
    let mut words = Agreement::default();
    let mut sent_to = 0;
    let mut job: Option<Job> = None;
    let mut open = true;

    loop {
        if job.is_none() {
            // Finished phrases go first, so text never arrives out of order.
            let next = if let Some(f) = finished.front() {
                Some((f.phrase, &f.audio, true))
            } else if config.mode == Mode::WordByWord {
                splitter
                    .current()
                    .filter(|p| p.end() >= (sent_to + refresh).max(p.start + samples(FIRST_PASS)))
                    .map(|p| (current, p, false))
            } else {
                None
            };
            if let Some((phrase, audio, last)) = next {
                if !last {
                    sent_to = audio.end();
                }
                job = Some(Job {
                    phrase,
                    start: audio.start,
                    end: audio.end(),
                    last,
                    result: Box::pin(transcribe(audio.samples.clone())),
                });
            } else if !open {
                return;
            }
        }

        tokio::select! {
            chunk = audio.recv(), if open => {
                let done = match chunk {
                    Some(samples) => splitter.push(&samples),
                    None => {
                        open = false;
                        splitter.finish().into_iter().collect()
                    }
                };
                for audio in done {
                    // The final pass covers this phrase, so drop a pass still running.
                    job = job.filter(|j| j.last);
                    finished.push_back(Finished {
                        phrase: current,
                        audio,
                        words: std::mem::take(&mut words),
                    });
                    current += 1;
                }
            }
            result = async { job.as_mut().expect("guarded").result.as_mut().await }, if job.is_some() => {
                let Job { phrase, start, end, last, .. } = job.take().expect("guarded");
                let (stable, tentative) = if last {
                    let f = finished.pop_front().expect("a final job has a finished phrase");
                    let text = match result {
                        // Two passes heard words here, so don't wipe them.
                        Ok(text) if text.is_empty() => f.words.settled(),
                        Ok(text) => text,
                        Err(e) => {
                            let _ = events.send(Event::Error { speaker, message: e.to_string() });
                            f.words.latest()
                        }
                    };
                    (text, String::new())
                } else {
                    match result {
                        Ok(text) if text.is_empty() => continue,
                        Ok(text) => words.update(&text),
                        // Not fatal: a later pass covers the same audio.
                        Err(_) => continue,
                    }
                };
                let ms = |samples: u64| samples * 1000 / u64::from(SAMPLE_RATE);
                let _ = events.send(Event::Phrase {
                    speaker,
                    phrase,
                    start_ms: ms(start),
                    end_ms: ms(end),
                    stable,
                    tentative,
                    done: last,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{sync::mpsc, time::sleep};

    const SECOND: usize = SAMPLE_RATE as usize;

    /// Plays (seconds, is speech) parts at real speed on tokio's paused test clock.
    async fn play<F, R>(mode: Mode, parts: &[(f32, bool)], transcribe: F) -> Vec<Event>
    where
        F: Fn(Vec<i16>) -> R + Send + Sync,
        R: Future<Output = Result<String, SttError>> + Send,
    {
        let audio: Vec<i16> = parts
            .iter()
            .flat_map(|&(s, speech)| vec![i16::from(speech); (s * SECOND as f32) as usize])
            .collect();
        let (audio_tx, audio_rx) = mpsc::channel(100);
        let (event_tx, mut event_rx) = mpsc::unbounded_channel();
        let config = LiveConfig {
            speaker: Speaker::Me,
            mode,
            refresh: Duration::from_secs(1),
        };
        let splitter = PhraseSplitter::new(Box::new(|f| f.iter().any(|&s| s > 0)));
        let feed = async move {
            for chunk in audio.chunks(SECOND / 10) {
                audio_tx.send(chunk.to_vec()).await.unwrap();
                sleep(Duration::from_millis(100)).await;
            }
        };
        tokio::join!(
            feed,
            run_with(splitter, config, audio_rx, event_tx, transcribe)
        );
        let mut events = Vec::new();
        while let Some(e) = event_rx.recv().await {
            events.push(e);
        }
        events
    }

    /// (phrase, stable, tentative, done) for each phrase event.
    fn texts(events: &[Event]) -> Vec<(u64, &str, &str, bool)> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Phrase {
                    phrase,
                    stable,
                    tentative,
                    done,
                    ..
                } => Some((*phrase, stable.as_str(), tentative.as_str(), *done)),
                Event::Error { .. } => None,
            })
            .collect()
    }

    /// Pretends that one word is spoken per second.
    fn count(samples: Vec<i16>) -> String {
        (1..=samples.len() / SECOND)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[tokio::test(start_paused = true)]
    async fn word_by_word_grows_then_finishes() {
        let events = play(Mode::WordByWord, &[(3.2, true), (1.0, false)], |s| async {
            sleep(Duration::from_millis(200)).await;
            Ok(count(s))
        })
        .await;
        assert_eq!(
            texts(&events),
            [
                (0, "", "1", false),
                (0, "1", "2", false),
                (0, "1 2 3", "", true),
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn phrase_by_phrase_sends_one_request_per_phrase() {
        let parts = [(2.2, true), (1.0, false), (1.2, true), (1.0, false)];
        let events = play(Mode::PhraseByPhrase, &parts, |s| async { Ok(count(s)) }).await;
        assert_eq!(texts(&events), [(0, "1 2", "", true), (1, "1", "", true)]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_server_delays_text_but_keeps_every_phrase_in_order() {
        let parts = [(2.2, true), (0.8, false)].repeat(4);
        let events = play(Mode::WordByWord, &parts, |s| async {
            sleep(Duration::from_secs(5)).await;
            Ok(count(s))
        })
        .await;
        let done: Vec<u64> = texts(&events).iter().filter(|t| t.3).map(|t| t.0).collect();
        assert_eq!(done, [0, 1, 2, 3]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_final_pass_keeps_the_words_already_shown() {
        let events = play(
            Mode::WordByWord,
            &[(2.8, true), (1.0, false)],
            |s| async move {
                // Only the final pass includes the pause.
                if s.last() == Some(&0) {
                    return Err(SttError::Server {
                        status: 500,
                        message: "busy".into(),
                    });
                }
                Ok(count(s))
            },
        )
        .await;
        assert_eq!(texts(&events).last(), Some(&(0, "1 2", "", true)));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Error { message, .. } if message.contains("busy"))));
    }

    #[tokio::test(start_paused = true)]
    async fn an_empty_final_pass_keeps_only_settled_words() {
        let events = play(
            Mode::WordByWord,
            &[(2.8, true), (1.0, false)],
            |s| async move {
                let last = s.last() == Some(&0);
                Ok(if last { String::new() } else { count(s) })
            },
        )
        .await;
        assert_eq!(texts(&events).last(), Some(&(0, "1", "", true)));
    }

    #[tokio::test(start_paused = true)]
    async fn silence_sends_no_requests() {
        let events = play(Mode::WordByWord, &[(5.0, false)], |_| async {
            panic!("nothing was said")
        })
        .await;
        assert!(events.is_empty());
    }
}
