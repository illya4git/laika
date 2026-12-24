//! Captures from Windows through WASAPI.

use std::collections::VecDeque;

use laika_core::{stt::SAMPLE_RATE, Speaker};
use wasapi::{
    initialize_mta, AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, SampleType,
    StreamMode, WasapiError, WaveFormat,
};

/// Room for a delayed poll, in 100 ns units.
const BUFFER: i64 = 2_000_000;

pub type Error = WasapiError;

/// Prepares the current thread for capturing.
pub fn init_thread() {
    // Only fails if the thread already uses another COM mode; it's new.
    let _ = initialize_mta();
}

pub struct Stream {
    client: AudioClient,
    capture: AudioCaptureClient,
    direction: Direction,
    device_id: String,
    bytes: VecDeque<u8>,
}

impl Stream {
    /// Starts capturing the default device for `speaker`.
    pub fn open(speaker: Speaker) -> Result<Self, Error> {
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
            bytes: VecDeque::new(),
        })
    }

    /// Takes what was captured since the last call, without waiting for more.
    pub fn read(&mut self) -> Result<Vec<i16>, Error> {
        while self.capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            self.capture.read_from_device_to_deque(&mut self.bytes)?;
        }
        let samples = self
            .bytes
            .make_contiguous()
            .as_chunks()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect();
        self.bytes.clear();
        Ok(samples)
    }

    /// Whether another device has become the default since this one was opened.
    pub fn default_changed(&mut self) -> Result<bool, Error> {
        let default = DeviceEnumerator::new()?.get_default_device(self.direction)?;
        Ok(default.get_id()? != self.device_id)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}
