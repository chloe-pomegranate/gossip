use colored::Colorize;

pub fn chat_header(model: &str, profile_name: &str) {
    eprintln!(
        "   {} {} {}",
        "model:".truecolor(180, 140, 210),
        model.truecolor(219, 112, 219).bold(),
        format!("({})", profile_name).truecolor(140, 140, 140),
    );
    eprintln!(
        "   {}",
        "type 'exit' or 'quit' to leave".truecolor(140, 140, 140)
    );
    eprintln!();
}

pub fn user_prompt() -> String {
    format!("{}", "you ✦ ".truecolor(219, 112, 219).bold())
}

pub fn model_prompt(model: &str) -> String {
    format!("{}", format!("{model} ✦ ").truecolor(140, 200, 219).bold())
}

pub fn error(msg: &str) -> String {
    format!(
        "{} {}",
        "✗".truecolor(255, 100, 100).bold(),
        msg.truecolor(255, 100, 100)
    )
}

pub fn success(msg: &str) -> String {
    format!(
        "{} {}",
        "✓".truecolor(140, 219, 140).bold(),
        msg.truecolor(140, 219, 140)
    )
}

pub fn dim(msg: &str) -> String {
    format!("{}", msg.truecolor(140, 140, 140))
}

pub fn profile_name(name: &str, is_default: bool) -> String {
    if is_default {
        format!(
            "{} {}",
            name.truecolor(219, 112, 219).bold(),
            "✦".truecolor(219, 112, 219)
        )
    } else {
        format!("{}", name.truecolor(180, 140, 210))
    }
}

pub fn label(text: &str) -> String {
    format!("{}", text.truecolor(140, 140, 140))
}
