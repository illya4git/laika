//! Laika's transcription and chat logic, usable without an app window. Nothing here may
//! depend on Tauri or on one system, so it can be tested without either.

mod agreement;
pub mod chat;
pub mod files;
pub mod live;
mod phrases;
pub mod stt;

use serde::{Deserialize, Serialize};

/// Which audio stream a piece of transcript came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    /// The local microphone.
    Me,
    /// System audio: everyone else on the call.
    Others,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaker_uses_the_names_the_ui_expects() {
        assert_eq!(serde_json::to_string(&Speaker::Me).unwrap(), "\"me\"");
        assert_eq!(
            serde_json::to_string(&Speaker::Others).unwrap(),
            "\"others\""
        );
    }
}
