//! User settings, kept as plain JSON in the app's config folder.

use std::{fs, io, path::Path};

use laika_core::{
    chat::Provider,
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
    /// Attaches a screenshot to the next question. Empty for none.
    pub screenshot_hotkey: String,
    pub hide_from_capture: bool,
    pub quick_prompts: Vec<QuickPrompt>,
    pub chat: ChatSettings,
}

/// A button that sends a prompt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickPrompt {
    pub name: String,
    pub prompt: String,
    /// Empty for none.
    pub hotkey: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatSettings {
    pub provider: Provider,
    pub claude: ProgramSettings,
    pub antigravity: ProgramSettings,
    pub prompt: String,
    /// Lets the AI run commands and change files.
    pub all_tools: bool,
    /// From older files. Never saved.
    #[serde(flatten, skip_serializing)]
    old: OldChat,
}

/// What each provider has its own of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramSettings {
    pub command: String,
    pub model: String,
    /// Empty for the model's default.
    pub effort: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
struct OldChat {
    /// These were for Claude, the only provider.
    command: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    /// `none`, `readFiles` or `all`.
    tools: Option<String>,
}

/// Linux needs a login shell to find the program when Laika starts from the app menu.
fn default_command(program: &str) -> String {
    if cfg!(windows) {
        program.into()
    } else {
        format!(r#"bash -lc 'exec {program} "$@"' {program}"#)
    }
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            provider: Provider::Claude,
            claude: ProgramSettings {
                command: default_command("claude"),
                model: "sonnet".into(),
                effort: String::new(),
            },
            antigravity: ProgramSettings {
                command: default_command("agy"),
                model: "gemini-helium".into(),
                effort: String::new(),
            },
            prompt: "You are Laika, a meeting assistant. Answer questions about the meeting \
                     briefly, in the language of the question. If the transcript doesn't \
                     contain the answer, say so."
                .into(),
            all_tools: false,
            old: OldChat::default(),
        }
    }
}

/// They name the language, because the chat's own prompt asks for the language of the question.
fn default_quick_prompts() -> Vec<QuickPrompt> {
    [
        (
            "Answer",
            "Answer the last question that someone else asked in the meeting. Write only what I \
             can say out loud, in the language of the meeting.",
        ),
        (
            "Explain",
            "Explain briefly and simply what is being discussed right now, in the language of \
             the meeting.",
        ),
        (
            "Questions",
            "Suggest up to three good questions that I could ask now, in the language of the \
             meeting.",
        ),
        (
            "Summary",
            "Summarise the meeting so far in its language: the main points, the decisions, and \
             who has to do what.",
        ),
    ]
    .into_iter()
    .zip(1..)
    .map(|((name, prompt), number)| QuickPrompt {
        name: name.into(),
        prompt: prompt.into(),
        hotkey: format!("Ctrl+Alt+Shift+Digit{number}"),
    })
    .collect()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8000/v1".into(),
            model: String::new(),
            api_key: String::new(),
            language: Language::Auto,
            detects_language: false,
            mode: Mode::WordByWord,
            refresh_ms: 1000,
            opacity: 78,
            hotkey: "Ctrl+Alt+Space".into(),
            screenshot_hotkey: "Ctrl+Alt+Shift+Space".into(),
            hide_from_capture: true,
            quick_prompts: default_quick_prompts(),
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
        let old = std::mem::take(&mut settings.chat.old);
        if let Some(tools) = old.tools {
            settings.chat.all_tools = tools == "all";
        }
        let claude = &mut settings.chat.claude;
        for (old, new) in [
            (old.command, &mut claude.command),
            (old.model, &mut claude.model),
            (old.effort, &mut claude.effort),
        ] {
            if let Some(old) = old {
                *new = old;
            }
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
        assert_eq!(settings.base_url, Settings::default().base_url);
    }

    #[test]
    fn removed_quick_prompts_stay_removed() {
        let prompts = |json: &[u8]| Settings::parse(json).unwrap().quick_prompts;
        assert_eq!(prompts(b"{}").len(), 4);
        assert!(prompts(br#"{"quickPrompts":[]}"#).is_empty());
    }

    #[test]
    fn older_files_that_let_the_model_detect_the_language_still_do() {
        let old = br#"{"language":"uk","detectsLanguage":true}"#;
        assert_eq!(Settings::parse(old).unwrap().language, Language::Auto);
        let old = br#"{"language":"uk","detectsLanguage":false}"#;
        assert_eq!(Settings::parse(old).unwrap().language, Language::Ukrainian);
    }

    #[test]
    fn older_chat_settings_carry_over() {
        let old =
            br#"{"chat":{"command":"wsl claude","model":"opus","effort":"low","prompt":"Hi","tools":"all","context":["/a"]}}"#;
        let settings = Settings::parse(old).unwrap();
        assert_eq!(settings.chat.provider, Provider::Claude);
        assert_eq!(settings.chat.claude.command, "wsl claude");
        assert_eq!(settings.chat.claude.model, "opus");
        assert_eq!(settings.chat.claude.effort, "low");
        assert_eq!(settings.chat.prompt, "Hi");
        assert!(settings.chat.all_tools);
        let limited = br#"{"chat":{"tools":"readFiles"}}"#;
        assert!(!Settings::parse(limited).unwrap().chat.all_tools);
        assert_eq!(
            settings.chat.antigravity,
            ChatSettings::default().antigravity
        );

        let saved = serde_json::to_vec(&settings).unwrap();
        assert_eq!(Settings::parse(&saved).unwrap(), settings);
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
            "screenshotHotkey",
            "hideFromCapture",
            "quickPrompts",
            "chat",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(json["language"], "auto");
        assert_eq!(json["mode"], "wordByWord");
        assert_eq!(json["chat"]["allTools"], false);
        assert_eq!(json["chat"]["provider"], "claude");
        for provider in ["claude", "antigravity"] {
            for key in ["command", "model", "effort"] {
                assert!(
                    json["chat"][provider].get(key).is_some(),
                    "{provider} {key}"
                );
            }
        }
    }
}
