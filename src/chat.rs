use crate::client::{self, Message};
use crate::config::Profile;
use crate::style;
use std::io::{self, Write};

pub async fn run(profile: &Profile, profile_name: &str, system: Option<&str>) {
    style::chat_header(&profile.model, profile_name);

    let mut history: Vec<Message> = Vec::new();

    if let Some(sys) = system {
        history.push(Message {
            role: "system".into(),
            content: sys.to_string(),
        });
        eprintln!("{} {}", style::label("system:"), style::dim(sys));
        eprintln!();
    }

    loop {
        eprint!("{}", style::user_prompt());
        io::stderr().flush().unwrap();

        let mut input = String::new();
        match io::stdin().read_line(&mut input) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }

        let trimmed = input.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "exit" || trimmed == "quit" {
            eprintln!("{}", style::dim("bye! ✨"));
            break;
        }

        history.push(Message {
            role: "user".into(),
            content: trimmed.to_string(),
        });

        eprint!("{}", style::model_prompt(&profile.model));
        io::stderr().flush().unwrap();

        match client::send_message_streaming(profile, &history).await {
            Ok(response) => {
                history.push(Message {
                    role: "assistant".into(),
                    content: response,
                });
            }
            Err(e) => {
                eprintln!("\n{}", style::error(&e.to_string()));
            }
        }

        println!();
    }
}
