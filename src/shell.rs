use std::process::Command;
use std::time::Instant;

/// Run a shell command via `sh -c`, capturing merged stdout+stderr.
/// Returns (output_lines, exit_code, duration_ms).
///
/// Runs in a blocking thread pool so it doesn't block the async runtime.
pub async fn run_command(command: String) -> (Vec<String>, i32, u64) {
    let start = Instant::now();

    let result = tokio::task::spawn_blocking(move || {
        Command::new("sh")
            .arg("-c")
            .arg(&command)
            .output()
    })
    .await;

    let duration_ms = start.elapsed().as_millis() as u64;

    match result {
        Ok(Ok(output)) => {
            // merge stdout + stderr in order of appearance
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

            let combined = if stderr.is_empty() {
                stdout
            } else if stdout.is_empty() {
                stderr
            } else {
                format!("{stdout}{stderr}")
            };

            let lines: Vec<String> = combined
                .lines()
                .map(|l| l.to_string())
                .collect();

            let exit_code = output.status.code().unwrap_or(-1);
            (lines, exit_code, duration_ms)
        }
        Ok(Err(e)) => (
            vec![format!("error: failed to spawn process: {e}")],
            -1,
            duration_ms,
        ),
        Err(e) => (
            vec![format!("error: task panicked: {e}")],
            -1,
            duration_ms,
        ),
    }
}
