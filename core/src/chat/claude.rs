//! What's specific to Claude Code: its options, messages and login check.

use serde_json::{json, Value};

use super::{system_prompt, Account, ChatConfig, Update};

pub(super) fn arguments(config: &ChatConfig, wsl: bool) -> Vec<String> {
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
        &system_prompt(config, wsl),
    ]
    .map(str::to_owned)
    .into();
    let mut add = |more: &[&str]| args.extend(more.iter().map(|s| s.to_string()));
    if !config.effort.is_empty() {
        add(&["--effort", &config.effort]);
    }
    if config.all_tools {
        add(&["--tools", "default", "--permission-mode", "auto"]);
    } else {
        // Without other rules, these can only read the folder that Claude runs
        // in. Without setting sources, no saved rule can allow more.
        add(&["--tools", "Read,Grep,Glob", "--setting-sources", ""]);
    }
    args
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
    fn sends_effort_only_when_chosen() {
        let mut c = config("claude");
        assert!(values(&arguments(&c, false), "--effort").is_empty());
        c.effort = "low".into();
        assert_eq!(values(&arguments(&c, false), "--effort"), ["low"]);
    }

    #[test]
    fn can_only_read_its_folder_unless_all_tools_are_on() {
        let mut c = config("claude");
        c.folder = r"C:\Me\chat".into();
        let args = arguments(&c, true);
        assert_eq!(values(&args, "--tools"), ["Read,Grep,Glob"]);
        assert_eq!(values(&args, "--setting-sources"), [""]);
        assert!(!args.contains(&"--permission-mode".into()));
        let prompt = values(&args, "--system-prompt")[0];
        assert!(prompt.starts_with("Be brief.") && prompt.ends_with(" /mnt/c/Me/chat"));

        c.all_tools = true;
        assert_eq!(values(&arguments(&c, true), "--tools"), ["default"]);
    }
}
