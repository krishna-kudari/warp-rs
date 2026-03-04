use serde_json::json;

const SYSTEM_PROMPT: &str = "\
You are a shell command assistant for a terminal application. \
The user will describe what they want to do in natural language. \
Respond with ONLY the exact shell command to accomplish it — nothing else. \
No explanation. No markdown. No backticks. Just the raw command string. \
If you need to chain commands, use &&, |, or ; as appropriate. \
Assume a POSIX-compatible shell (bash/zsh) on macOS or Linux.";

/// Ask a local Ollama model to suggest a shell command for a natural-language query.
/// Uses OLLAMA_BASE_URL (default http://localhost:11434) and OLLAMA_MODEL (default llama3.2).
pub async fn suggest_command(
    query: &str,
    base_url: &str,
    model: &str,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/chat", base_url.trim_end_matches('/'));

    let body = json!({
        "model": model,
        "stream": false,
        "messages": [
            { "role": "system", "content": SYSTEM_PROMPT },
            { "role": "user", "content": query }
        ]
    });

    let response = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Ollama request failed: {e}"))?;

    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        return Err(format!("Ollama API error {status}: {text}"));
    }

    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("failed to parse Ollama response: {e}"))?;

    let command = json["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();

    if command.is_empty() {
        Err("Ollama returned an empty response".to_string())
    } else {
        Ok(command)
    }
}
