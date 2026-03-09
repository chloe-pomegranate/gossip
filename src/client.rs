use crate::config::Profile;
use crate::highlight::StreamHighlighter;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

#[derive(Debug, Serialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    stream: bool,
}

// Non-streaming response types
#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: String,
}

// Streaming response types (SSE chunks)
#[derive(Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: Delta,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
}

fn build_request(
    profile: &Profile,
    messages: &[Message],
    stream: bool,
) -> (String, reqwest::RequestBuilder) {
    let url = format!(
        "{}/chat/completions",
        profile.base_url.trim_end_matches('/')
    );
    let body = ChatRequest {
        model: profile.model.clone(),
        messages: messages.to_vec(),
        stream,
    };
    let client = reqwest::Client::new();
    let req = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", profile.api_key))
        .header("Content-Type", "application/json")
        .json(&body);
    (url, req)
}

/// Send a message and return the full response as a string (no streaming).
pub async fn send_message(
    profile: &Profile,
    messages: &[Message],
) -> Result<String, Box<dyn std::error::Error>> {
    let (_url, req) = build_request(profile, messages, false);
    let response = req.send().await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("API error ({status}): {body}").into());
    }

    let chat_response: ChatResponse = response.json().await?;
    let content = chat_response
        .choices
        .first()
        .map(|c| c.message.content.clone())
        .unwrap_or_default();

    Ok(content)
}

/// Send a message and stream tokens to stdout as they arrive. Returns the full response.
pub async fn send_message_streaming(
    profile: &Profile,
    messages: &[Message],
) -> Result<String, Box<dyn std::error::Error>> {
    let (_url, req) = build_request(profile, messages, true);
    let response = req.send().await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("API error ({status}): {body}").into());
    }

    let mut full_response = String::new();
    let mut stream = response.bytes_stream();
    let mut highlighter = StreamHighlighter::new();

    // Buffer for incomplete SSE lines across chunks
    let mut buffer = String::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));

        // Process complete lines from the buffer
        while let Some(newline_pos) = buffer.find('\n') {
            let line = buffer[..newline_pos].trim().to_string();
            buffer = buffer[newline_pos + 1..].to_string();

            if line.is_empty() || !line.starts_with("data: ") {
                continue;
            }

            let data = &line["data: ".len()..];

            if data == "[DONE]" {
                break;
            }

            if let Ok(chunk) = serde_json::from_str::<StreamChunk>(data) {
                for choice in &chunk.choices {
                    if let Some(content) = &choice.delta.content {
                        let rendered = highlighter.push(content);
                        if !rendered.is_empty() {
                            print!("{rendered}");
                            io::stdout().flush()?;
                        }
                        full_response.push_str(content);
                    }
                }
            }
        }
    }

    // Flush any remaining buffered content
    let remaining = highlighter.finish();
    if !remaining.is_empty() {
        print!("{remaining}");
        io::stdout().flush()?;
    }

    println!();
    Ok(full_response)
}
