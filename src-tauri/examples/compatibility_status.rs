//! Read-only compatibility report; omits conversation text and account identifiers.
fn main() -> anyhow::Result<()> {
    use claude_plus_plus_lib::{codex, computer_use, discovery, fastmode, procs, promptblock, unify};
    let report = discovery::scan_all();
    let code = unify::plan_unify(&report.combos, discovery::PoolKind::Code);
    let code_links = report.combos.iter()
        .filter(|c| c.pool == discovery::PoolKind::Code && c.is_junction).count();
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "roots": report.roots.iter().map(|root| &root.label).collect::<Vec<_>>(),
        "codeStorage": {
            "selectedProfile": code.as_ref().map(|p| &p.canonical.root_label),
            "links": code_links,
            "repairable": code.as_ref().map_or(0, |p| p.repairable.len()),
            "pendingMerges": code.as_ref().map_or(0, |p| p.to_merge.len()),
        },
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
