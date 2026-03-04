use serde_json::json;

const SYSTEM_PROMPT: &str = "\
You are a shell command assistant for a terminal application. \
The user will describe what they want to do in natural language. \
Respond with ONLY the exact shell command to accomplish it — nothing else. \
No explanation. No markdown. No backticks. Just the raw command string. \
If you need to chain commands, use &&, |, or ; as appropriate. \
Assume a POSIX-compatible shell (bash/zsh) on macOS or Linux.";

/// Ask Claude to suggest a shell command for a natural-language query.
/// Requires ANTHROPIC_API_KEY to be set in the environment.
pub async fn suggest_command(query: &str, api_key: &str) -> Result<String, String> {
    let client = reqwest::Client::new();

    let body = json!({
        "model": "claude-sonnet-4-20250514",
        "max_tokens": 256,
        "system": SYSTEM_PROMPT,
        "messages": [
            { "role": "user", "content": query }
        ]
    });

    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;

    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        return Err(format!("API error {status}: {text}"));
    }

    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("failed to parse response: {e}"))?;

    let command = json["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();

    if command.is_empty() {
        Err("Claude returned an empty response".to_string())
    } else {
        Ok(command)
    }
}
