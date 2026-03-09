mod chat;
mod client;
mod config;
mod highlight;
mod style;

use clap::{Parser, Subcommand};
use std::io::IsTerminal;

#[derive(Parser)]
#[command(name = "gossip", about = "a cute terminal CLI for chatting with LLMs ✦", version)]
struct Cli {
    /// Use a named profile instead of default
    #[arg(long, global = true)]
    profile: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Send a one-shot query to an LLM
    Ask {
        /// The question to ask (optional if --from is used)
        question: Option<String>,

        /// Save response to a file instead of stdout
        #[arg(long)]
        out: Option<String>,

        /// Set a system prompt
        #[arg(long)]
        system: Option<String>,

        /// Read message content from a file
        #[arg(long)]
        from: Option<String>,
    },

    /// Start an interactive chat session
    Chat {
        /// Set a system prompt for the session
        #[arg(long)]
        system: Option<String>,
    },

    /// Manage API profiles
    Profile {
        #[command(subcommand)]
        command: ProfileCommands,
    },
}

#[derive(Subcommand)]
enum ProfileCommands {
    /// List all saved profiles
    List,

    /// Interactively create a new profile
    Add,

    /// Change the default profile
    SetDefault {
        /// Name of the profile to set as default
        name: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let mut cfg = config::load_config();

    match cli.command {
        Commands::Ask { question, out, system, from } => {
            let (_name, profile) = config::resolve_profile(&cfg, cli.profile.as_deref());

            // Read from stdin if it's being piped
            let stdin_content = if !std::io::stdin().is_terminal() {
                let mut buf = String::new();
                if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf) {
                    eprintln!("{}", style::error(&format!("reading stdin: {e}")));
                    std::process::exit(1);
                }
                if buf.trim().is_empty() { None } else { Some(buf) }
            } else {
                None
            };

            // Read from file if --from is set
            let file_content = from.map(|path| {
                std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| {
                        eprintln!("{}", style::error(&format!("reading {path}: {e}")));
                        std::process::exit(1);
                    })
            });

            // Build the message content from available sources
            let parts: Vec<&str> = [
                question.as_deref(),
                file_content.as_deref(),
                stdin_content.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect();

            if parts.is_empty() {
                eprintln!("{}", style::error("provide a question, use --from, or pipe to stdin"));
                std::process::exit(1);
            }

            let content = parts.join("\n\n");

            let mut messages = Vec::new();
            let system_prompt = system.or(profile.system_prompt.clone());
            if let Some(sys) = system_prompt {
                messages.push(client::Message { role: "system".into(), content: sys });
            }
            messages.push(client::Message { role: "user".into(), content });

            let result = if out.is_some() {
                client::send_message(&profile, &messages).await
            } else {
                client::send_message_streaming(&profile, &messages).await
            };

            match result {
                Ok(response) => {
                    if let Some(path) = out {
                        std::fs::write(&path, &response)
                            .unwrap_or_else(|e| {
                                eprintln!("{}", style::error(&format!("writing to {path}: {e}")));
                                std::process::exit(1);
                            });
                        eprintln!("{}", style::success(&format!("response saved to {path}")));
                    }
                }
                Err(e) => {
                    eprintln!("{}", style::error(&e.to_string()));
                    std::process::exit(1);
                }
            }
        }
        Commands::Chat { system } => {
            let (name, profile) = config::resolve_profile(&cfg, cli.profile.as_deref());
            let system_prompt = system.or(profile.system_prompt.clone());
            chat::run(&profile, &name, system_prompt.as_deref()).await;
        }
        Commands::Profile { command } => match command {
            ProfileCommands::List => {
                config::list_profiles(&cfg);
            }
            ProfileCommands::Add => {
                config::add_profile(&mut cfg);
            }
            ProfileCommands::SetDefault { name } => {
                config::set_default(&mut cfg, &name);
            }
        },
    }
}
