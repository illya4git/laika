//! Captures from Linux through the PulseAudio API, which PipeWire also provides.

use std::{
    cell::RefCell,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use laika_core::{stt::SAMPLE_RATE, Speaker};
use libpulse_binding::{
    context::{self, Context},
    def::BufferAttr,
    error::PAErr,
    mainloop::standard::{IterateResult, Mainloop},
    sample::{Format, Spec},
    stream::{self, PeekResult},
};

const TIMEOUT: Duration = Duration::from_secs(3);
/// Audio per delivery, in bytes: 40 ms. The server's own default can be seconds.
const FRAGMENT: u32 = SAMPLE_RATE * 2 * 40 / 1000;
/// Every output has a source with this ending, which records what it plays.
const MONITOR: &str = ".monitor";

pub type Error = String;

/// Prepares the current thread for capturing.
pub fn init_thread() {}

pub struct Stream {
    // Dropped in this order.
    stream: stream::Stream,
    server: Server,
    speaker: Speaker,
    source: String,
}

impl Stream {
    /// Starts capturing the default device for `speaker`.
    pub fn open(speaker: Speaker) -> Result<Self, Error> {
        let mut server = Server::connect()?;
        let source = server.default_source(speaker)?;
        let spec = Spec {
            format: Format::S16le,
            rate: SAMPLE_RATE,
            channels: 1,
        };
        let name = match speaker {
            Speaker::Me => "Microphone",
            Speaker::Others => "PC audio",
        };
        let mut stream = stream::Stream::new(&mut server.context, name, &spec, None)
            .ok_or("can't create a stream")?;
        let buffer = BufferAttr {
            maxlength: u32::MAX,
            fragsize: FRAGMENT,
            ..Default::default()
        };
        stream
            .connect_record(
                Some(&source),
                Some(&buffer),
                stream::FlagSet::ADJUST_LATENCY,
            )
            .map_err(text)?;
        server.wait(|| match stream.get_state() {
            stream::State::Ready => Some(Ok(())),
            stream::State::Failed | stream::State::Terminated => {
                Some(Err(format!("can't open {source}")))
            }
            _ => None,
        })??;
        Ok(Self {
            stream,
            server,
            speaker,
            source,
        })
    }

    /// Takes what was captured since the last call, without waiting for more.
    pub fn read(&mut self) -> Result<Vec<i16>, Error> {
        self.server.update()?;
        if self.stream.get_state() != stream::State::Ready {
            return Err("the device was disconnected".into());
        }
        let mut samples = Vec::new();
        loop {
            match self.stream.peek().map_err(text)? {
                PeekResult::Empty => return Ok(samples),
                PeekResult::Hole(bytes) => samples.resize(samples.len() + bytes / 2, 0),
                PeekResult::Data(bytes) => {
                    samples.extend(bytes.as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)));
                }
            }
            self.stream.discard().map_err(text)?;
        }
    }

    /// Whether another device has become the default since this one was opened.
    pub fn default_changed(&mut self) -> Result<bool, Error> {
        Ok(self.server.default_source(self.speaker)? != self.source)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.stream.disconnect();
    }
}

/// A connection to the sound server.
struct Server {
    // Dropped in this order.
    context: Context,
    mainloop: Mainloop,
}

impl Server {
    fn connect() -> Result<Self, Error> {
        let mainloop = Mainloop::new().ok_or("can't create a PulseAudio main loop")?;
        let context = Context::new(&mainloop, "Laika").ok_or("can't create a connection")?;
        let mut server = Self { context, mainloop };
        server
            .context
            .connect(None, context::FlagSet::NOFLAGS, None)
            .map_err(|e| format!("can't reach the sound server: {}", text(e)))?;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            server.update()?;
            if server.context.get_state() == context::State::Ready {
                return Ok(server);
            }
            pause(deadline)?;
        }
    }

    /// Handles pending messages without blocking.
    fn update(&mut self) -> Result<(), Error> {
        loop {
            match self.mainloop.iterate(false) {
                IterateResult::Success(0) => break,
                IterateResult::Success(_) => {}
                IterateResult::Err(e) => return Err(text(e)),
                IterateResult::Quit(_) => return Err("the sound server connection ended".into()),
            }
        }
        match self.context.get_state() {
            context::State::Failed | context::State::Terminated => Err(format!(
                "can't reach the sound server: {}",
                text(self.context.errno())
            )),
            _ => Ok(()),
        }
    }

    /// Handles messages until `ready` returns something.
    fn wait<T>(&mut self, mut ready: impl FnMut() -> Option<T>) -> Result<T, Error> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            self.update()?;
            if let Some(value) = ready() {
                return Ok(value);
            }
            pause(deadline)?;
        }
    }

    /// The name of the source that currently carries `speaker`.
    fn default_source(&mut self, speaker: Speaker) -> Result<String, Error> {
        let answer = Rc::new(RefCell::new(None));
        let slot = answer.clone();
        let _request = self.context.introspect().get_server_info(move |info| {
            let name = match speaker {
                Speaker::Me => &info.default_source_name,
                Speaker::Others => &info.default_sink_name,
            };
            *slot.borrow_mut() = Some(name.as_deref().map(str::to_owned));
        });
        let device = self.wait(|| answer.borrow_mut().take())?;
        source_name(speaker, device.as_deref().unwrap_or_default())
    }
}

fn text(error: PAErr) -> String {
    error
        .to_string()
        .unwrap_or_else(|| format!("error {}", error.0))
}

fn pause(deadline: Instant) -> Result<(), Error> {
    if Instant::now() >= deadline {
        return Err("the sound server doesn't answer".into());
    }
    thread::sleep(Duration::from_millis(2));
    Ok(())
}

/// The source to record, given the name of the default input or output.
fn source_name(speaker: Speaker, device: &str) -> Result<String, Error> {
    match speaker {
        _ if device.is_empty() => Err("no device found".into()),
        // Without a microphone, the server can offer an output's monitor instead.
        Speaker::Me if device.ends_with(MONITOR) => Err("no device found".into()),
        Speaker::Me => Ok(device.into()),
        Speaker::Others => Ok(format!("{device}{MONITOR}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_takes_pc_audio_for_the_microphone() {
        assert_eq!(source_name(Speaker::Me, "mic").unwrap(), "mic");
        assert_eq!(source_name(Speaker::Others, "out").unwrap(), "out.monitor");
        assert!(source_name(Speaker::Me, "out.monitor").is_err());
        assert!(source_name(Speaker::Me, "").is_err());
        assert!(source_name(Speaker::Others, "").is_err());
    }
}
