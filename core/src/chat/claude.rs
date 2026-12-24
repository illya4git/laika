//! What's specific to Claude Code: its options, messages and login check.

use serde_json::{json, Value};

use super::{shown_path, system_prompt, Account, ChatConfig, Tools, Update};

pub(super) fn arguments(config: &ChatConfig, wsl: bool) -> Vec<String> {
    let context: Vec<String> = config.context.iter().map(|p| shown_path(p, wsl)).collect();
    let prompt = system_prompt(config, &context);
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        // Leaves out the user's coding setup: CLAUDE.md, hooks, plugins and MCP servers.
        "--safe-mode",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--model",
        &config.model,
        "--system-prompt",
        &prompt,
    ]
    .map(str::to_owned)
    .into();
    let mut add = |more: &[&str]| args.extend(more.iter().map(|s| s.to_string()));
    if !config.effort.is_empty() {
        add(&["--effort", &config.effort]);
    }
    match config.tools {
        // Without setting sources, no saved permission rule can allow more files.
        Tools::None => add(&["--tools", "", "--setting-sources", ""]),
        Tools::ReadFiles => add(&["--tools", "Read,Grep,Glob", "--setting-sources", ""]),
        Tools::All => add(&["--tools", "default", "--permission-mode", "auto"]),
    }
    if config.tools != Tools::None {
        for (path, shown) in config.context.iter().zip(&context) {
            if path.is_dir() {
                add(&["--add-dir", shown]);
            } else {
                add(&["--allowedTools", &read_rule(shown)]);
            }
        }
    }
    args
}

/// Allows reading one file. Rules need a leading `//` for absolute paths, and
/// write `C:\` as `/c/`.
fn read_rule(path: &str) -> String {
    let path = path.replace('\\', "/");
    let path = match path.split_once(":/") {
        Some((drive, rest)) if drive.len() == 1 => {
            format!("{}/{rest}", drive.to_ascii_lowercase())
        }
        _ => path,
    };
    format!("Read(//{})", path.trim_start_matches('/'))
}

pub(super) fn message(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}})
}

pub(super) fn read(event: &Value) -> Option<Update> {
    match event["type"].as_str()? {
        "stream_event" => {
            let event = &event["event"];
            let block = &event["content_block"];
            if let Some(text) = event["delta"]["text"].as_str() {
                Some(Update::Text(text.into()))
            } else if block["type"] == "tool_use" {
                let name = block["name"].as_str().unwrap_or("tool").into();
                Some(Update::Tool(name))
            } else if block["type"] == "text" {
                Some(Update::Paragraph)
            } else {
                None
            }
        }
        "result" if event["is_error"] == true => {
            let reason = event["result"].as_str().or(event["subtype"].as_str());
            Some(Update::Failed(reason.map(Into::into)))
        }
        "result" => Some(Update::Done),
        _ => None,
    }
}

pub(super) const STATUS: [&str; 2] = ["auth", "status"];

/// `None` if nobody is signed in.
pub(super) fn account(status: &Value) -> Option<Account> {
    let text = |key: &str| status[key].as_str().map(Into::into);
    (status["loggedIn"] == true).then(|| Account {
        email: text("email"),
        plan: text("subscriptionType"),
        expires_at: text("loginExpiresAt"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::config;
    use super::*;

    /// The values that follow each use of a flag.
    fn values<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
        args.windows(2)
            .filter(|w| w[0] == flag)
            .map(|w| w[1].as_str())
            .collect()
    }

    #[test]
    fn read_rules_use_the_form_claude_code_expects() {
        assert_eq!(
            read_rule(r"C:\Users\Me\a b.txt"),
            "Read(//c/Users/Me/a b.txt)"
        );
        assert_eq!(read_rule("/home/me/a.txt"), "Read(//home/me/a.txt)");
    }

    #[test]
    fn sends_effort_only_when_chosen() {
        let mut c = config("claude");
        assert!(values(&arguments(&c, false), "--effort").is_empty());
        c.effort = "low".into();
        assert_eq!(values(&arguments(&c, false), "--effort"), ["low"]);
    }

    #[test]
    fn context_files_need_a_tool_setting_that_can_read() {
        let mut c = config("claude");
        c.context = vec!["/tmp".into(), "/no/such/notes.txt".into()];
        let args = arguments(&c, false);
        assert_eq!(values(&args, "--tools"), [""]);
        assert!(values(&args, "--add-dir").is_empty());
        assert!(!values(&args, "--system-prompt")[0].contains("notes.txt"));

        c.tools = Tools::ReadFiles;
        let args = arguments(&c, false);
        assert_eq!(values(&args, "--tools"), ["Read,Grep,Glob"]);
        assert_eq!(values(&args, "--add-dir"), ["/tmp"]);
        assert_eq!(
            values(&args, "--allowedTools"),
            ["Read(//no/such/notes.txt)"]
        );
        let prompt = values(&args, "--system-prompt")[0];
        assert!(prompt.starts_with("Be brief.") && prompt.contains("- /no/such/notes.txt"));
    }
}
