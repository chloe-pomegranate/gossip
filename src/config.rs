use crate::style;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub default_profile: Option<String>,
    pub profiles: HashMap<String, Profile>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Profile {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub system_prompt: Option<String>,
}

fn config_path() -> PathBuf {
    let config_dir = match dirs::config_dir() {
        Some(dir) => dir.join("gossip"),
        None => {
            eprintln!("{}", style::error("could not determine config directory"));
            std::process::exit(1);
        }
    };
    config_dir.join("config.toml")
}

pub fn load_config() -> Config {
    let path = config_path();

    if !path.exists() {
        let config = Config {
            default_profile: Some("default".into()),
            profiles: HashMap::from([(
                "default".into(),
                Profile {
                    api_key: "your-api-key-here".into(),
                    base_url: "https://api.anthropic.com/v1".into(),
                    model: "claude-sonnet-4-20250514".into(),
                    system_prompt: None,
                },
            )]),
        };
        save_config(&config);
        eprintln!(
            "{}",
            style::success(&format!("created config at {}", path.display()))
        );
        return config;
    }

    let contents = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", style::error(&format!("reading config at {}: {e}", path.display())));
            std::process::exit(1);
        }
    };
    match toml::from_str(&contents) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("{}", style::error(&format!("parsing config at {}: {e}", path.display())));
            std::process::exit(1);
        }
    }
}

pub fn save_config(config: &Config) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            eprintln!("{}", style::error(&format!("creating config directory: {e}")));
            std::process::exit(1);
        }
    }
    let contents = match toml::to_string_pretty(config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", style::error(&format!("serializing config: {e}")));
            std::process::exit(1);
        }
    };
    if let Err(e) = fs::write(&path, contents) {
        eprintln!("{}", style::error(&format!("writing config: {e}")));
        std::process::exit(1);
    }
}

pub fn resolve_profile(config: &Config, profile_flag: Option<&str>) -> (String, Profile) {
    let name = profile_flag
        .or(config.default_profile.as_deref())
        .unwrap_or("default");

    let profile = config
        .profiles
        .get(name)
        .cloned()
        .unwrap_or_else(|| {
            eprintln!("{}", style::error(&format!("profile '{name}' not found in config")));
            std::process::exit(1);
        });

    (name.to_string(), profile)
}

pub fn list_profiles(config: &Config) {
    let default_name = config.default_profile.as_deref().unwrap_or("default");

    if config.profiles.is_empty() {
        println!("{}", style::dim("no profiles configured"));
        return;
    }

    for (name, profile) in &config.profiles {
        let is_default = name == default_name;
        println!("{}", style::profile_name(name, is_default));
        println!("  {} {}", style::label("model:"), profile.model);
        println!("  {} {}", style::label("url:"), profile.base_url);
        if let Some(sys) = &profile.system_prompt {
            println!("  {} {}", style::label("system:"), style::dim(sys));
        }
        println!();
    }
}

fn prompt(label: &str, default: &str) -> String {
    eprint!(
        "{} {} ",
        style::label(label),
        style::dim(&format!("[{default}]:"))
    );
    io::stderr().flush().unwrap();
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    let trimmed = input.trim();
    if trimmed.is_empty() {
        default.into()
    } else {
        trimmed.into()
    }
}

pub fn add_profile(config: &mut Config) {
    let name = prompt("profile name", "new");
    let api_key = prompt("api key", "your-api-key-here");
    let base_url = prompt("base url", "https://api.openai.com/v1");
    let model = prompt("model", "gpt-4o");
    let system_prompt = prompt("system prompt (optional)", "");
    let system_prompt = if system_prompt.is_empty() {
        None
    } else {
        Some(system_prompt)
    };

    config.profiles.insert(
        name.clone(),
        Profile {
            api_key,
            base_url,
            model,
            system_prompt,
        },
    );
    save_config(config);
    println!("{}", style::success(&format!("profile '{name}' saved")));
}

pub fn set_default(config: &mut Config, name: &str) {
    if !config.profiles.contains_key(name) {
        eprintln!("{}", style::error(&format!("profile '{name}' does not exist")));
        std::process::exit(1);
    }
    config.default_profile = Some(name.into());
    save_config(config);
    println!(
        "{}",
        style::success(&format!("default profile set to '{name}'"))
    );
}
