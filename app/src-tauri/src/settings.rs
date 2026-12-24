//! User settings, kept as plain JSON in the app's config folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use laika_core::{
    chat::Tools,
    live::Mode,
    stt::{Language, SttConfig},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub base_url: String,
    pub model: String,
    /// Stored unencrypted for now.
    pub api_key: String,
    pub language: Language,
    /// From older files, where it overrode `language`. Never saved.
    #[serde(skip_serializing)]
    detects_language: bool,
    pub mode: Mode,
    pub refresh_ms: u64,
    /// How solid the window's background is, in percent.
    pub opacity: u8,
    /// Opens and closes the panel from any app. Empty for none.
    pub hotkey: String,
    pub hide_from_capture: bool,
    pub chat: ChatSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatSettings {
    pub command: String,
    pub model: String,
    /// Empty for the model's default.
    pub effort: String,
    pub prompt: String,
    pub tools: Tools,
    pub context: Vec<PathBuf>,
}

/// Linux needs a login shell to find Claude Code when Laika starts from the app menu.
const CLAUDE_COMMAND: &str = if cfg!(windows) {
    "claude"
} else {
    r#"bash -lc 'exec claude "$@"' claude"#
};

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            command: CLAUDE_COMMAND.into(),
            model: "sonnet".into(),
            effort: String::new(),
            prompt: "You are Laika, a meeting assistant. Answer questions about the meeting \
                     briefly, in the language of the question. If the transcript doesn't \
                     contain the answer, say so."
                .into(),
            tools: Tools::None,
            context: Vec::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8000/v1".into(),
            model: "istupakov/parakeet-tdt-0.6b-v3-onnx".into(),
            api_key: String::new(),
            language: Language::Auto,
            detects_language: false,
            mode: Mode::WordByWord,
            refresh_ms: 1000,
            opacity: 78,
            hotkey: "Ctrl+Alt+Space".into(),
            hide_from_capture: true,
            chat: ChatSettings::default(),
        }
    }
}

impl Settings {
    pub fn stt(&self) -> SttConfig {
        SttConfig {
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            api_key: self.api_key.clone(),
        }
    }

    fn parse(bytes: &[u8]) -> serde_json::Result<Self> {
        let mut settings: Self = serde_json::from_slice(bytes)?;
        if std::mem::take(&mut settings.detects_language) {
            settings.language = Language::Auto;
        }
        Ok(settings)
    }

    /// Defaults if the file doesn't exist yet.
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(Self::parse(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(settings.language, Language::English);
        assert_eq!(settings.model, Settings::default().model);
    }

    #[test]
    fn older_files_that_let_the_model_detect_the_language_still_do() {
        let old = br#"{"language":"uk","detectsLanguage":true}"#;
        assert_eq!(Settings::parse(old).unwrap().language, Language::Auto);
        let old = br#"{"language":"uk","detectsLanguage":false}"#;
        assert_eq!(Settings::parse(old).unwrap().language, Language::Ukrainian);
    }

    #[test]
    fn uses_the_names_the_ui_expects() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        for key in [
            "baseUrl",
            "model",
            "apiKey",
            "language",
            "mode",
            "refreshMs",
            "opacity",
            "hotkey",
            "hideFromCapture",
            "chat",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(json["language"], "auto");
        assert_eq!(json["mode"], "wordByWord");
        assert_eq!(json["chat"]["tools"], "none");
    }
}
