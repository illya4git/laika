//! Captures the microphone and system audio from Windows.

use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use laika_core::{stt::SAMPLE_RATE, Speaker};
use tokio::sync::mpsc::{channel, Receiver, Sender};
use wasapi::{
    initialize_mta, AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, SampleType,
    StreamMode, WasapiError, WaveFormat,
};

const POLL: Duration = Duration::from_millis(20);
/// Room for a delayed poll, in 100 ns units.
const BUFFER: i64 = 2_000_000;
/// Windows sends nothing while no sound plays. After this long, silence is
/// filled in so that phrases still end and both streams keep the same clock.
const GAP: Duration = Duration::from_millis(200);
const DEVICE_CHECK: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(1);

/// Stops capturing when dropped.
pub struct Capture(Arc<AtomicBool>);

impl Drop for Capture {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Captures the default device for `speaker` as mono samples at [`SAMPLE_RATE`].
///
/// While `muted` is set, the device is released and the stream is silent.
/// Follows changes of the default device. `on_error` is called once per
/// problem, while capture keeps retrying.
pub fn start(
    speaker: Speaker,
    muted: Arc<AtomicBool>,
    on_error: impl Fn(String) + Send + 'static,
) -> (Capture, Receiver<Vec<i16>>) {
    let (sender, receiver) = channel(500);
    let stop = Arc::new(AtomicBool::new(false));
    let capture = Capture(stop.clone());
    thread::spawn(move || {
        // Only fails if the thread already uses another COM mode; it's new.
        let _ = initialize_mta();
        let mut output = Output::new(sender);
        let mut failing = false;
        while !stop.load(Ordering::Relaxed) && output.open {
            if muted.load(Ordering::Relaxed) {
                failing = false;
                thread::sleep(POLL);
                output.fill_gap();
                continue;
            }
            match Stream::open(speaker) {
                Ok(stream) => {
                    failing = false;
                    if let Err(e) = stream.pump(&stop, &muted, &mut output) {
                        eprintln!("{speaker:?} audio stopped, reconnecting: {e}");
                    }
                }
                Err(e) => {
                    if !failing {
                        failing = true;
                        on_error(describe(speaker, &e));
                    }
                    thread::sleep(RETRY);
                    output.fill_gap();
                }
            }
        }
    });
    (capture, receiver)
}

fn describe(speaker: Speaker, error: &WasapiError) -> String {
    let device = match speaker {
        Speaker::Me => "microphone",
        Speaker::Others => "system audio",
    };
    format!("can't capture {device}: {error}")
}

/// Sends samples on, keeping count so that gaps can be filled.
struct Output {
    sender: Sender<Vec<i16>>,
    start: Instant,
    last_data: Instant,
    sent: u64,
    open: bool,
}

impl Output {
    fn new(sender: Sender<Vec<i16>>) -> Self {
        let now = Instant::now();
        Self {
            sender,
            start: now,
            last_data: now,
            sent: 0,
            open: true,
        }
    }

    fn data(&mut self, samples: Vec<i16>) {
        self.last_data = Instant::now();
        self.send(samples);
    }

    fn fill_gap(&mut self) {
        if self.last_data.elapsed() < GAP {
            return;
        }
        let expected = self.start.elapsed().as_millis() as u64 * u64::from(SAMPLE_RATE) / 1000;
        let missing = expected.saturating_sub(self.sent);
        if missing > 0 {
            self.send(vec![0; missing as usize]);
        }
    }

    fn send(&mut self, samples: Vec<i16>) {
        self.sent += samples.len() as u64;
        self.open &= self.sender.blocking_send(samples).is_ok();
    }
}

struct Stream {
    client: AudioClient,
    capture: AudioCaptureClient,
    direction: Direction,
    device_id: String,
}

impl Stream {
    fn open(speaker: Speaker) -> Result<Self, WasapiError> {
        // Capturing from an output device records what it plays.
        let direction = match speaker {
            Speaker::Me => Direction::Capture,
            Speaker::Others => Direction::Render,
        };
        let device = DeviceEnumerator::new()?.get_default_device(direction)?;
        let mut client = device.get_iaudioclient()?;
        let format = WaveFormat::new(16, 16, SampleType::Int, SAMPLE_RATE as usize, 1, None);
        let mode = StreamMode::PollingShared {
            autoconvert: true,
            buffer_duration_hns: BUFFER,
        };
        client.initialize_client(&format, Direction::Capture, mode, None)?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Self {
            client,
            capture,
            direction,
            device_id: device.get_id()?,
        })
    }

    /// Runs until stopped or muted, the default device changes, or the device fails.
    fn pump(
        &self,
        stop: &AtomicBool,
        muted: &AtomicBool,
        output: &mut Output,
    ) -> Result<(), WasapiError> {
        let mut bytes = VecDeque::new();
        let mut checked = Instant::now();
        while !stop.load(Ordering::Relaxed) && !muted.load(Ordering::Relaxed) && output.open {
            while self.capture.get_next_packet_size()?.unwrap_or(0) > 0 {
                self.capture.read_from_device_to_deque(&mut bytes)?;
                let samples = bytes
                    .make_contiguous()
                    .as_chunks()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b))
                    .collect();
                bytes.clear();
                output.data(samples);
            }
            output.fill_gap();
            if checked.elapsed() >= DEVICE_CHECK {
                checked = Instant::now();
                let default = DeviceEnumerator::new()?.get_default_device(self.direction)?;
                if default.get_id()? != self.device_id {
                    break;
                }
            }
            thread::sleep(POLL);
        }
        self.client.stop_stream()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_gaps_with_silence_only_after_a_pause() {
        let (sender, mut receiver) = channel(10);
        let mut output = Output::new(sender);
        output.data(vec![7; 160]);
        output.fill_gap();
        assert_eq!(receiver.try_recv().unwrap(), [7; 160]);
        assert!(receiver.try_recv().is_err());

        thread::sleep(GAP * 2);
        output.fill_gap();
        let silence = receiver.try_recv().unwrap();
        assert!(silence.iter().all(|&s| s == 0));
        let elapsed = output.start.elapsed().as_secs_f32();
        let sent = output.sent as f32 / SAMPLE_RATE as f32;
        assert!(
            (elapsed - sent).abs() < 0.05,
            "{elapsed}s passed, {sent}s sent"
        );
    }
}
