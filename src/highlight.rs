use colored::Colorize;
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::{as_24_bit_terminal_escaped, LinesWithEndings};

pub struct StreamHighlighter {
    ss: SyntaxSet,
    ts: ThemeSet,
    state: State,
    code_buffer: String,
    lang: String,
}

enum State {
    Normal,
    InCodeBlock,
}

impl StreamHighlighter {
    pub fn new() -> Self {
        Self {
            ss: SyntaxSet::load_defaults_newlines(),
            ts: ThemeSet::load_defaults(),
            state: State::Normal,
            code_buffer: String::new(),
            lang: String::new(),
        }
    }

    /// Feed a token from the stream. Returns text to print (may be empty if buffering a code block).
    pub fn push(&mut self, token: &str) -> String {
        self.code_buffer.push_str(token);

        match self.state {
            State::Normal => self.process_normal(),
            State::InCodeBlock => self.process_code_block(),
        }
    }

    /// Call when the stream is done to flush any remaining buffered content.
    pub fn finish(&mut self) -> String {
        self.code_buffer.push('\n');

        let mut output = match self.state {
            State::Normal => self.process_normal(),
            State::InCodeBlock => self.process_code_block(),
        };

        if matches!(self.state, State::InCodeBlock) {
            let remaining = std::mem::take(&mut self.code_buffer);
            output.push_str(&self.render_highlighted(&remaining));
            self.state = State::Normal;
        } else {
            let remaining = std::mem::take(&mut self.code_buffer);
            output.push_str(&remaining);
        }

        output
    }

    fn process_normal(&mut self) -> String {
        let mut output = String::new();

        while let Some(newline_pos) = self.code_buffer.find('\n') {
            let line = self.code_buffer[..newline_pos].to_string();
            self.code_buffer = self.code_buffer[newline_pos + 1..].to_string();

            if let Some(lang) = line.trim_start().strip_prefix("```") {
                let lang = lang.trim();
                self.lang = if lang.is_empty() {
                    "txt".to_string()
                } else {
                    lang.to_string()
                };
                self.state = State::InCodeBlock;
                self.code_buffer = std::mem::take(&mut self.code_buffer);

                let code_output = self.process_code_block();
                output.push_str(&code_output);
                return output;
            }

            output.push_str(&render_markdown_line(&line));
            output.push('\n');
        }

        output
    }

    fn process_code_block(&mut self) -> String {
        let mut output = String::new();
        let mut code_lines = String::new();

        while let Some(newline_pos) = self.code_buffer.find('\n') {
            let line = self.code_buffer[..newline_pos].to_string();
            self.code_buffer = self.code_buffer[newline_pos + 1..].to_string();

            if line.trim_start().starts_with("```") {
                let header = format!(" {} ", self.lang);
                output.push_str(&format!(
                    "{}\n",
                    header.truecolor(140, 140, 140).on_truecolor(40, 44, 52)
                ));
                output.push_str(&self.render_highlighted(&code_lines));
                output.push_str(&format!(
                    "{}\n",
                    " ".repeat(40).on_truecolor(40, 44, 52)
                ));
                self.state = State::Normal;

                let normal_output = self.process_normal();
                output.push_str(&normal_output);
                return output;
            }

            code_lines.push_str(&line);
            code_lines.push('\n');
        }

        let mut new_buffer = code_lines;
        new_buffer.push_str(&self.code_buffer);
        self.code_buffer = new_buffer;
        output
    }

    fn render_highlighted(&self, code: &str) -> String {
        let theme = &self.ts.themes["base16-ocean.dark"];
        let syntax = self
            .ss
            .find_syntax_by_token(&self.lang)
            .unwrap_or_else(|| self.ss.find_syntax_plain_text());

        let mut h = HighlightLines::new(syntax, theme);
        let mut output = String::new();

        for line in LinesWithEndings::from(code) {
            let ranges = h.highlight_line(line, &self.ss).unwrap_or_default();
            let escaped = as_24_bit_terminal_escaped(&ranges, false);
            output.push_str(&escaped);
        }

        output.push_str("\x1b[0m");
        output
    }
}

/// Render a single line of markdown with terminal styling.
fn render_markdown_line(line: &str) -> String {
    // Headers
    if let Some(text) = line.strip_prefix("### ") {
        return format!(
            "   {}",
            render_inline(text).truecolor(180, 140, 210).bold()
        );
    }
    if let Some(text) = line.strip_prefix("## ") {
        return format!(
            "  {}",
            render_inline(text).truecolor(219, 112, 219).bold()
        );
    }
    if let Some(text) = line.strip_prefix("# ") {
        return format!(
            " {}",
            render_inline(text).truecolor(219, 112, 219).bold().underline()
        );
    }

    // Horizontal rules
    let trimmed = line.trim();
    if (trimmed == "---" || trimmed == "***" || trimmed == "___") && trimmed.len() >= 3 {
        return format!("{}", "─".repeat(40).truecolor(80, 80, 80));
    }

    // Bullet lists
    if let Some(text) = line.strip_prefix("- ") {
        return format!(
            " {} {}",
            "·".truecolor(219, 112, 219),
            render_inline(text)
        );
    }
    if let Some(text) = line.strip_prefix("* ") {
        return format!(
            " {} {}",
            "·".truecolor(219, 112, 219),
            render_inline(text)
        );
    }

    // Numbered lists — detect "1. ", "2. " etc
    if let Some(rest) = strip_numbered_list(line) {
        return format!(
            " {} {}",
            "·".truecolor(219, 112, 219),
            render_inline(rest)
        );
    }

    // Regular line — just process inline markdown
    render_inline(line)
}

/// Strip a numbered list prefix like "1. " and return the rest.
fn strip_numbered_list(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut i = 0;

    // Skip leading whitespace
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }

    // Expect digits
    let digit_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }

    if i == digit_start || i >= bytes.len() {
        return None;
    }

    // Expect ". "
    if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b' ' {
        Some(&line[i + 2..])
    } else {
        None
    }
}

/// Process inline markdown: **bold**, *italic*, `code`.
fn render_inline(text: &str) -> String {
    let mut output = String::new();
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        // Inline code: `...`
        if chars[i] == '`' {
            if let Some(end) = find_closing(&chars, i + 1, '`') {
                let code: String = chars[i + 1..end].iter().collect();
                output.push_str(&format!(
                    "{}",
                    format!(" {code} ")
                        .truecolor(192, 197, 206)
                        .on_truecolor(40, 44, 52)
                ));
                i = end + 1;
                continue;
            }
        }

        // Bold: **...**
        if i + 1 < len && chars[i] == '*' && chars[i + 1] == '*' {
            if let Some(end) = find_closing_double(&chars, i + 2, '*') {
                let inner: String = chars[i + 2..end].iter().collect();
                output.push_str(&format!("{}", inner.bold()));
                i = end + 2;
                continue;
            }
        }

        // Italic: *...*
        if chars[i] == '*' {
            if let Some(end) = find_closing(&chars, i + 1, '*') {
                let inner: String = chars[i + 1..end].iter().collect();
                output.push_str(&format!("{}", inner.italic()));
                i = end + 1;
                continue;
            }
        }

        output.push(chars[i]);
        i += 1;
    }

    output
}

/// Find the position of a closing single delimiter character.
fn find_closing(chars: &[char], start: usize, delim: char) -> Option<usize> {
    for i in start..chars.len() {
        if chars[i] == delim {
            return Some(i);
        }
    }
    None
}

/// Find the position of a closing double delimiter (e.g. **).
fn find_closing_double(chars: &[char], start: usize, delim: char) -> Option<usize> {
    for i in start..chars.len() - 1 {
        if chars[i] == delim && chars[i + 1] == delim {
            return Some(i);
        }
    }
    None
}
