//! What's specific to Antigravity CLI: its options, messages and login check.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

use super::{shown_path, system_prompt, Account, ChatConfig, Tools, Update};

/// The agent's name, and the name of the file that defines it.
const AGENT: &str = "laika";

/// The model can't list folders, so the prompt names up to this many files.
const MAX_FILES: usize = 200;

/// Writes the agent that carries the prompt, because there's no option for it.
/// Antigravity finds it in the folder it runs in.
pub(super) fn prepare(config: &ChatConfig, wsl: bool) -> io::Result<()> {
    let folder = config.folder.join(".agents").join("agents");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(format!("{AGENT}.md")), agent(config, wsl))
}

fn agent(config: &ChatConfig, wsl: bool) -> String {
    // An unknown name here makes every question fail.
    let tools = match config.tools {
        Tools::None => "",
        Tools::ReadFiles => "read_file",
        Tools::All => "read_file, write_file, edit_file, run_command, search_web",
    };
    let (files, complete) = context_files(&config.context);
    let files: Vec<String> = files.iter().map(|p| shown_path(p, wsl)).collect();
    let mut prompt = system_prompt(config, &files);
    if config.tools != Tools::None && !complete {
        prompt += &format!("\n- (more files, but only the first {MAX_FILES} are listed)");
    }
    // Leaving out the default parts also leaves out the user's rules.
    format!(
        "---\nname: {AGENT}\ndescription: Answers questions about a meeting.\n\
         tools: [{tools}]\nexcludeDefaultComponents: true\n---\n{prompt}\n"
    )
}

/// The chosen files and those inside the chosen folders, without hidden ones,
/// and whether that's all of them.
fn context_files(context: &[PathBuf]) -> (Vec<PathBuf>, bool) {
    let mut files = Vec::new();
    // Taken from the end, so everything goes in reversed.
    let mut left: Vec<PathBuf> = context.iter().rev().cloned().collect();
    while let Some(path) = left.pop() {
        if files.len() == MAX_FILES {
            return (files, false);
        }
        if path.is_dir() {
            let mut inside = visible_entries(&path);
            inside.sort_by(|a, b| b.cmp(a));
            left.extend(inside);
        } else {
            files.push(path);
        }
    }
    (files, true)
}

/// Skips links, which could lead out of the folder or in circles.
fn visible_entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink()))
        .map(|e| e.path())
        .collect()
}

pub(super) fn arguments(config: &ChatConfig, wsl: bool) -> Vec<String> {
    let mut args: Vec<String> = [
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--disable-slash-commands",
        "--agent",
        AGENT,
        "--model",
        &config.model,
        "--settings",
        &settings(config, wsl).to_string(),
    ]
    .map(str::to_owned)
    .into();
    let mut add = |more: &[&str]| args.extend(more.iter().map(|s| s.to_string()));
    if !config.effort.is_empty() {
        add(&["--effort", &config.effort]);
    }
    if config.tools == Tools::All {
        add(&["--mode", "auto"]);
    }
    args
}

/// Settings for this process only. Its permissions replace the user's own.
fn settings(config: &ChatConfig, wsl: bool) -> Value {
    if config.tools == Tools::All {
        return json!({"permissions": {"deny": ["mcp(*)"]}});
    }
    let mut deny = vec![
        "command(*)",
        "write_file(*)",
        "read_url(*)",
        "execute_url(*)",
        "mcp(*)",
    ];
    let mut allow = Vec::new();
    if config.tools == Tools::ReadFiles {
        let paths = config.context.iter().map(|p| shown_path(p, wsl));
        allow.extend(paths.map(|p| format!("read_file({p})")));
    } else {
        deny.push("read_file(*)");
    }
    // The usual mode here is "auto", which reads any file without asking.
    json!({
        "agentMode": "",
        "toolPermission": "request-review",
        "permissions": {"allow": allow, "deny": deny},
    })
}

pub(super) fn message(text: &str) -> Value {
    json!({"event": "user", "message": {"content": text}})
}

pub(super) fn read(event: &Value) -> Option<Update> {
    match event["event"].as_str()? {
        "step_update" => {
            let step = &event["step_update"];
            match step["step_type"].as_str()? {
                "agent_response" => step["text_delta"].as_str().map(|t| Update::Text(t.into())),
                "tool" if step["state"] == "ACTIVE" => Some(Update::Tool(
                    step["tool_name"].as_str().unwrap_or("tool").into(),
                )),
                _ => None,
            }
        }
        "result" => {
            let result = &event["result"];
            if result["status"] == "SUCCESS" {
                return Some(Update::Done);
            }
            let reason = [&result["error"], &result["status"]]
                .into_iter()
                .filter_map(Value::as_str)
                .find(|r| !r.is_empty());
            Some(Update::Failed(reason.map(Into::into)))
        }
        _ => None,
    }
}

pub(super) const STATUS: [&str; 2] = ["login", "--status"];

/// Reads `Signed in as a@b.c (Google OAuth).`, if it's still written that way.
pub(super) fn account(output: &str) -> Account {
    let email = output
        .split_once("Signed in as ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .map(|word| word.trim_end_matches('.'))
        .filter(|word| word.contains('@'));
    Account {
        email: email.map(Into::into),
        plan: None,
        expires_at: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{tests::config, Provider};
    use super::*;

    fn agy(tools: Tools, context: Vec<PathBuf>) -> ChatConfig {
        ChatConfig {
            provider: Provider::Antigravity,
            model: "gemini-helium".into(),
            tools,
            context,
            ..config("agy")
        }
    }

    /// An empty folder that's removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("laika-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn without_tools_nothing_is_allowed_or_mentioned() {
        let c = agy(Tools::None, vec!["/notes.txt".into()]);
        let agent = agent(&c, false);
        assert!(agent.contains("tools: []\nexcludeDefaultComponents: true\n---\nBe brief."));
        assert!(!agent.contains("notes.txt"));
        let settings = settings(&c, false);
        assert_eq!(settings["permissions"]["allow"], json!([]));
        let deny = settings["permissions"]["deny"].as_array().unwrap();
        assert!(deny.contains(&json!("read_file(*)")));
    }

    #[test]
    fn reading_is_limited_to_the_chosen_paths() {
        let c = agy(Tools::ReadFiles, vec![r"C:\Me\a b.txt".into()]);
        let settings = settings(&c, true);
        assert_eq!(settings["agentMode"], "");
        assert_eq!(
            settings["permissions"]["allow"],
            json!(["read_file(/mnt/c/Me/a b.txt)"])
        );
        let deny = settings["permissions"]["deny"].as_array().unwrap();
        assert!(deny.contains(&json!("command(*)")) && !deny.contains(&json!("read_file(*)")));
        assert!(agent(&c, true).contains("tools: [read_file]"));
        assert!(!arguments(&c, true).contains(&"--mode".into()));
    }

    #[test]
    fn names_the_files_in_folders() {
        let folder = Folder::new("files");
        fs::create_dir(folder.0.join("b")).unwrap();
        for file in ["a.txt", "b/c.txt", "d.txt", ".hidden"] {
            fs::write(folder.0.join(file), "").unwrap();
        }
        let (files, complete) = context_files(&[folder.0.clone(), "/last.txt".into()]);
        let expected = ["a.txt", "b/c.txt", "d.txt"].map(|f| folder.0.join(f));
        assert_eq!(files[..3], expected);
        assert_eq!(files[3..], [PathBuf::from("/last.txt")]);
        assert!(complete);
    }

    #[test]
    fn says_when_a_folder_has_too_many_files() {
        let folder = Folder::new("many");
        for i in 0..=MAX_FILES {
            fs::write(folder.0.join(i.to_string()), "").unwrap();
        }
        let c = agy(Tools::ReadFiles, vec![folder.0.clone()]);
        assert_eq!(context_files(&c.context).0.len(), MAX_FILES);
        assert!(agent(&c, false).contains("only the first 200"));
    }

    #[test]
    fn finds_the_email_in_the_login_status() {
        let email = |text| account(text).email;
        assert_eq!(
            email("Signed in as a@b.c (Google OAuth).\n").as_deref(),
            Some("a@b.c")
        );
        assert_eq!(email("Signed in with an API key"), None);
    }
}
