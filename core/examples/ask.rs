//! Asks the AI chat questions, one after another in the same conversation.
//!
//! `cargo run --example ask -- claude|antigravity COMMAND MODEL read|all [FILE]… -- QUESTION…`

use std::{io::Write, time::Instant};

use laika_core::{
    chat::{check, Chat, ChatConfig, ChatEvent, Provider},
    files::Files,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let split = args.iter().position(|a| a == "--");
    let (Some(split @ 4..), true) = (split, args.len() > 5) else {
        return Err("see the top of this file for the arguments".into());
    };
    let provider = match args[0].as_str() {
        "claude" => Provider::Claude,
        "antigravity" => Provider::Antigravity,
        other => return Err(format!("unknown provider {other}").into()),
    };
    let folder = std::env::temp_dir().join(format!("laika-ask-{}", args[0]));
    let mut files = Files::new(folder.join("chat"))?;
    for file in &args[4..split] {
        files.add(file.as_ref())?;
    }
    let mut list = String::from("<files>");
    for file in files.list() {
        list += &format!("\n{}", file.name);
    }
    list += "\n</files>\n\n";
    let config = ChatConfig {
        provider,
        command: args[1].clone(),
        model: args[2].clone(),
        effort: String::new(),
        prompt: "You are Laika, a meeting assistant. Answer briefly.".into(),
        all_tools: args[3] == "all",
        folder: files.folder().into(),
    };
    let test = ChatConfig {
        folder: folder.join("check"),
        ..config.clone()
    };
    std::fs::create_dir_all(&test.folder)?;

    let mut chat = Chat::start(&config)?;
    // At the same time, as the test in Settings can be.
    let (account, answers) = tokio::join!(check(&test), async {
        for question in &args[split + 1..] {
            println!("\n> {question}");
            let start = Instant::now();
            let mut first = None;
            chat.ask(
                &format!("{}{question}", std::mem::take(&mut list)),
                |event| {
                    match event {
                        ChatEvent::Text { text } => {
                            first.get_or_insert(start.elapsed());
                            print!("{text}");
                        }
                        ChatEvent::Tool { name } => println!("[{name}]"),
                    }
                    let _ = std::io::stdout().flush();
                },
            )
            .await?;
            println!("\n(first words after {first:.1?})");
        }
        Ok::<_, Box<dyn std::error::Error>>(())
    });
    println!("\ncheck: {account:?}");
    answers
}
