//! What's specific to Antigravity CLI: its options, messages and login check.

use std::{fs, io};

use serde_json::{json, Value};

use super::{system_prompt, Account, ChatConfig, Update};

/// The agent's name, and the name of the file that defines it.
const AGENT: &str = "laika";

/// Writes the agent that carries the prompt, because there's no option for it.
/// Antigravity finds it in the folder it runs in.
pub(super) fn prepare(config: &ChatConfig, wsl: bool) -> io::Result<()> {
    let folder = config.folder.join(".agents").join("agents");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(format!("{AGENT}.md")), agent(config, wsl))
}

fn agent(config: &ChatConfig, wsl: bool) -> String {
    // An unknown name here makes every question fail.
    let tools = if config.all_tools {
        "read_file, write_file, edit_file, run_command, search_web"
    } else {
        "read_file"
    };
    let prompt = system_prompt(config, wsl);
    // Leaving out the default parts also leaves out the user's rules.
    format!(
        "---\nname: {AGENT}\ndescription: Answers questions about a meeting.\n\
         tools: [{tools}]\nexcludeDefaultComponents: true\n---\n{prompt}\n"
    )
}

pub(super) fn arguments(config: &ChatConfig) -> Vec<String> {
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
        &settings(config).to_string(),
    ]
    .map(str::to_owned)
    .into();
    let mut add = |more: &[&str]| args.extend(more.iter().map(|s| s.to_string()));
    if !config.effort.is_empty() {
        add(&["--effort", &config.effort]);
    }
    if config.all_tools {
        add(&["--mode", "auto"]);
    }
    args
}

/// Settings for this process only. Its permissions replace the user's own.
fn settings(config: &ChatConfig) -> Value {
    if config.all_tools {
        return json!({"permissions": {"deny": ["mcp(*)"]}});
    }
    // Without other rules, only the folder that Antigravity runs in can be
    // read. The usual mode here is "auto", which reads any file without asking.
    json!({
        "agentMode": "",
        "toolPermission": "request-review",
        "permissions": {
            "allow": [],
            "deny": ["command(*)", "write_file(*)", "read_url(*)", "execute_url(*)", "mcp(*)"],
        },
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

    #[test]
    fn can_only_read_its_folder_unless_all_tools_are_on() {
        let mut c = ChatConfig {
            provider: Provider::Antigravity,
            folder: r"C:\Me\chat".into(),
            ..config("agy")
        };
        let file = agent(&c, true);
        assert!(file.contains("tools: [read_file]\nexcludeDefaultComponents: true\n---\nBe brief."));
        assert!(file.ends_with(" /mnt/c/Me/chat\n"));
        let limits = settings(&c);
        assert_eq!(limits["agentMode"], "");
        assert_eq!(limits["permissions"]["allow"], json!([]));
        assert!(!arguments(&c).contains(&"--mode".into()));

        c.all_tools = true;
        assert!(agent(&c, true).contains("run_command"));
        assert!(arguments(&c).contains(&"--mode".into()));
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
