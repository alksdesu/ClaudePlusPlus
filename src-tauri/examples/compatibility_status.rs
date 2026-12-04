//! Read-only compatibility report; omits conversation text and account identifiers.
fn main() -> anyhow::Result<()> {
    use claude_plus_plus_lib::{codex, computer_use, discovery, fastmode, procs, promptblock};
    let report = discovery::scan_all();
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "roots": report.roots.iter().map(|root| &root.label).collect::<Vec<_>>(),
        "sessionPools": report.combos.len(),
        "desktopSessions": report.combos.iter().map(|pool| pool.session_count).sum::<usize>(),
        "cliSessions": report.cli_sessions.len(),
        "codexSessions": codex::list_codex_sessions().len(),
        "desktopRunning": procs::any_desktop_running(),
        "codexRunning": procs::codex_running(),
        "fastMode": fastmode::status_readonly(),
        "nativeFeatures": computer_use::native::status()?,
        "promptBlocking": promptblock::status(),
    }))?);
    Ok(())
}
