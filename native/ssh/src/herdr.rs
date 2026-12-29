//! Lightweight `herdr-core` CLI JSON discovery & attach command builder.

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use crate::types::{
    HerdrAgentSnapshot, HerdrAgentStatus, HerdrPaneSnapshot, HerdrSessionSnapshot,
    HerdrWorkspaceSnapshot,
};

pub const HERDR_PATH_PREFIX: &str = "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:$PATH\"";
pub const HERDR_LS_CMD: &str = "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:$PATH\"; if command -v herdr-core >/dev/null 2>&1; then herdr-core ls --json 2>/dev/null; elif command -v hc >/dev/null 2>&1; then hc ls --json 2>/dev/null; fi";
pub const HERDR_EVENTS_CMD: &str = "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:$PATH\"; if command -v herdr-core >/dev/null 2>&1; then exec herdr-core events --json 2>/dev/null; elif command -v hc >/dev/null 2>&1; then exec hc events --json 2>/dev/null; else exit 127; fi";

#[derive(Debug, Deserialize)]
struct CoreLsResponse {
    #[serde(default)]
    terminals: Vec<CoreTerminal>,
}

#[derive(Debug, Deserialize)]
struct CoreTerminal {
    address: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    where_field: Option<String>,
    #[serde(default, rename = "where")]
    where_str: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    labels: Option<HashMap<String, String>>,
    #[serde(default)]
    focused: bool,
}

fn map_status(raw: Option<&str>) -> HerdrAgentStatus {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("working" | "running" | "busy" | "thinking") => HerdrAgentStatus::Working,
        Some("blocked" | "waiting" | "approval" | "needs_input" | "error") => {
            HerdrAgentStatus::Blocked
        }
        Some("done" | "finished" | "complete" | "completed") => HerdrAgentStatus::Done,
        Some("idle" | "ready" | "live") => HerdrAgentStatus::Idle,
        _ => HerdrAgentStatus::Unknown,
    }
}

fn status_rank(s: HerdrAgentStatus) -> u8 {
    match s {
        HerdrAgentStatus::Blocked => 0,
        HerdrAgentStatus::Done => 1,
        HerdrAgentStatus::Working => 2,
        HerdrAgentStatus::Idle => 3,
        HerdrAgentStatus::Unknown => 4,
    }
}

/// Safely shell-quote an argument for POSIX `sh`.
pub fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
    {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// Build the SSH command that attaches a PTY directly to a `herdr-core` terminal.
pub fn attach_command(terminal_id: &str) -> String {
    let q = shell_quote(terminal_id);
    format!(
        "{HERDR_PATH_PREFIX}; if command -v herdr-core >/dev/null 2>&1; then exec herdr-core attach {q} --history 200; else exec hc attach {q} --history 200; fi"
    )
}

/// Build the SSH command to cleanly kill/close a `herdr-core` terminal.
pub fn kill_command(terminal_id: &str) -> String {
    let q = shell_quote(terminal_id);
    format!(
        "{HERDR_PATH_PREFIX}; if command -v herdr-core >/dev/null 2>&1; then herdr-core kill {q}; else hc kill {q}; fi"
    )
}

/// Build the SSH command to persist a pin/unpin label on a `herdr-core` terminal
/// (`herdr.pinned=1` or `herdr.pinned=0`).
pub fn pin_command(terminal_id: &str, pinned: bool) -> String {
    let q = shell_quote(terminal_id);
    let val = if pinned { "1" } else { "0" };
    format!(
        "{HERDR_PATH_PREFIX}; if command -v herdr-core >/dev/null 2>&1; then herdr-core label {q} herdr.pinned={val}; elif command -v hc >/dev/null 2>&1; then hc label {q} herdr.pinned={val}; fi"
    )
}

/// Build the SSH command to start a new background `herdr-core` terminal running
/// an optional harness command (e.g. `pi`, `claude`, `codex`, `opencode`, `agy`).
pub fn run_command(harness: Option<&str>, workdir: Option<&str>, name: Option<&str>) -> String {
    let mut args = String::from("run --bg --json");
    if let Some(n) = name.map(str::trim).filter(|s| !s.is_empty()) {
        args.push_str(" --name ");
        args.push_str(&shell_quote(n));
    }
    if let Some(dir) = workdir.map(str::trim).filter(|s| !s.is_empty()) {
        args.push_str(" --cwd ");
        args.push_str(&shell_quote(dir));
    }
    if let Some(cmd) = harness.map(str::trim).filter(|s| !s.is_empty() && *s != "sh") {
        args.push_str(" -- ");
        args.push_str(&shell_quote(cmd));
    }
    format!(
        "{HERDR_PATH_PREFIX}; if command -v herdr-core >/dev/null 2>&1; then herdr-core {args}; elif command -v hc >/dev/null 2>&1; then hc {args}; else exit 127; fi"
    )
}

/// Extract the terminal address (e.g. `"t4"`) from `herdr-core run --bg --json` output.
pub fn parse_run_address(json_str: &str) -> Option<String> {
    let start = json_str.find('{')?;
    let val: serde_json::Value = serde_json::from_str(&json_str[start..]).ok()?;
    val.get("address")
        .or_else(|| val.get("terminal").and_then(|t| t.get("address")))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
        })
        .map(str::to_owned)
}

/// Parse the JSON output of `herdr-core ls --json` into Collie's `HerdrSessionSnapshot`.
pub fn parse_core_ls_json(json_str: &str, session_name: &str) -> Result<HerdrSessionSnapshot, String> {
    let start = json_str.find('{').ok_or("No JSON object in herdr-core output")?;
    let parsed: CoreLsResponse =
        serde_json::from_str(&json_str[start..]).map_err(|e| format!("Bad herdr-core JSON: {e}"))?;

    let mut ws_map: BTreeMap<String, (u32, HerdrAgentStatus, bool)> = BTreeMap::new();
    let mut panes = Vec::with_capacity(parsed.terminals.len());
    let mut agents = Vec::with_capacity(parsed.terminals.len());
    let mut focused_pane_id = None;

    for term in parsed.terminals {
        let where_raw = term
            .where_str
            .as_deref()
            .or(term.where_field.as_deref())
            .unwrap_or("default")
            .trim();
        let (ws_label, pane_hint) = match where_raw.split_once('/') {
            Some((left, right)) => (left.trim(), Some(right.trim())),
            None => (if where_raw.is_empty() { "default" } else { where_raw }, None),
        };
        let ws_key = ws_label.to_owned();
        let status = map_status(term.status.as_deref());
        let next_num = (ws_map.len() + 1) as u32;
        let entry = ws_map
            .entry(ws_key.clone())
            .or_insert((next_num, status, false));
        if status_rank(status) < status_rank(entry.1) {
            entry.1 = status;
        }
        if term.focused {
            entry.2 = true;
            focused_pane_id = Some(term.address.clone());
        }

        let display_label = term
            .name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| pane_hint.filter(|s| !s.is_empty()))
            .unwrap_or(&term.address)
            .to_owned();

        let agent_name = term.agent.clone();
        panes.push(HerdrPaneSnapshot {
            pane_id: term.address.clone(),
            terminal_id: term.address.clone(),
            workspace_id: ws_key.clone(),
            tab_id: ws_key,
            label: Some(display_label.clone()),
            title: Some(display_label),
            terminal_title: None,
            terminal_title_stripped: None,
            focused: term.focused,
            cwd: term.cwd,
            agent: agent_name.clone(),
            display_agent: agent_name.clone(),
            agent_status: status,
            state_labels: term.labels.clone(),
        });
        agents.push(HerdrAgentSnapshot {
            pane_id: term.address,
            agent: agent_name,
            agent_status: status,
            state_labels: term.labels,
        });
    }

    let mut workspaces: Vec<HerdrWorkspaceSnapshot> = ws_map
        .into_iter()
        .map(|(label, (number, agent_status, focused))| HerdrWorkspaceSnapshot {
            workspace_id: label.clone(),
            label,
            number,
            focused,
            agent_status,
        })
        .collect();
    workspaces.sort_by_key(|w| w.number);

    Ok(HerdrSessionSnapshot {
        session_name: session_name.to_owned(),
        focused_pane_id,
        workspaces,
        panes,
        agents,
    })
}

/// Parse either `herdr-core ls --json` or a legacy `herdr` `session.snapshot` JSON response.
pub fn parse_legacy_snapshot_json(json_str: &str, session_name: &str) -> Result<HerdrSessionSnapshot, String> {
    let start = json_str.find('{').ok_or("No JSON object in herdr output")?;
    let val: serde_json::Value =
        serde_json::from_str(&json_str[start..]).map_err(|e| format!("Bad herdr JSON: {e}"))?;
    let snap = val
        .get("result")
        .and_then(|r| r.get("snapshot"))
        .or_else(|| val.get("snapshot"))
        .unwrap_or(&val);
    let workspaces = snap
        .get("workspaces")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|w| HerdrWorkspaceSnapshot {
                    workspace_id: w["workspace_id"].as_str().unwrap_or_default().to_owned(),
                    label: w["label"].as_str().unwrap_or_default().to_owned(),
                    number: w["number"].as_u64().unwrap_or(1) as u32,
                    focused: w["focused"].as_bool().unwrap_or(false),
                    agent_status: map_status(w["agent_status"].as_str()),
                })
                .collect()
        })
        .unwrap_or_default();
    let panes = snap
        .get("panes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|p| {
                    let agent = p["agent"].as_str().map(ToOwned::to_owned);
                    let label = p["label"].as_str().map(ToOwned::to_owned);
                    HerdrPaneSnapshot {
                        pane_id: p["pane_id"].as_str().unwrap_or_default().to_owned(),
                        terminal_id: p["terminal_id"].as_str().unwrap_or_default().to_owned(),
                        workspace_id: p["workspace_id"].as_str().unwrap_or_default().to_owned(),
                        tab_id: p["tab_id"].as_str().unwrap_or_default().to_owned(),
                        label: label.clone(),
                        title: p["title"].as_str().map(ToOwned::to_owned).or(label),
                        terminal_title: p["terminal_title"].as_str().map(ToOwned::to_owned),
                        terminal_title_stripped: p["terminal_title_stripped"].as_str().map(ToOwned::to_owned),
                        focused: p["focused"].as_bool().unwrap_or(false),
                        cwd: p["cwd"].as_str().map(ToOwned::to_owned),
                        agent: agent.clone(),
                        display_agent: agent,
                        agent_status: map_status(p["agent_status"].as_str()),
                        state_labels: None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let focused_pane_id = snap["focused_pane_id"].as_str().map(ToOwned::to_owned);
    Ok(HerdrSessionSnapshot {
        session_name: session_name.to_owned(),
        focused_pane_id,
        workspaces,
        panes,
        agents: Vec::new(),
    })
}

/// Request a legacy `herdr` `session.snapshot` over its Unix socket via SSH `direct-streamlocal`.
pub async fn fetch_legacy_snapshot(
    session: &crate::ssh::SharedSession,
    session_name: &str,
) -> Result<HerdrSessionSnapshot, String> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let name = if session_name.trim().is_empty() {
        "default"
    } else {
        session_name.trim()
    };
    let home_bytes =
        crate::ssh::exec_command(session, "printf %s \"$HOME\"", std::time::Duration::from_secs(4))
            .await
            .map_err(|e| e.to_string())?;
    let home = String::from_utf8_lossy(&home_bytes).trim().to_owned();
    if home.is_empty() {
        return Err("Could not resolve remote $HOME for herdr socket".into());
    }
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.chars().any(char::is_control)
    {
        return Err("Invalid herdr session name".into());
    }
    let sock_path = format!("{home}/.config/herdr/sessions/{name}/herdr.sock");
    let channel = {
        let guard = session.lock().await;
        guard
            .channel_open_direct_streamlocal(sock_path)
            .await
            .map_err(|e| e.to_string())?
    };
    let mut stream = channel.into_stream();
    let req = format!(
        "{{\"id\":\"1\",\"method\":\"session.snapshot\",\"params\":{{\"session\":{}}}}}\n",
        serde_json::to_string(name).unwrap_or_else(|_| "\"default\"".into())
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let _ = stream.flush().await;
    let mut line = String::new();
    let mut reader = BufReader::new(tokio::io::AsyncReadExt::take(stream, 1024 * 1024));
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), reader.read_line(&mut line))
        .await
        .map_err(|_| "Timed out reading herdr session.snapshot".to_owned())?;
    parse_legacy_snapshot_json(&line, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_herdr_core_ls_json() {
        let sample = r#"hc: notice
{"hidden_finished":0,"terminals":[
  {"address":"t1","agent":"sh","cwd":"/home/collie/git/demo-api","state":"live","where":"demo / api"},
  {"address":"t2","agent":"claude","status":"blocked","cwd":"/home/collie/ml/eval","where":"ml / eval","labels":{"herdr.pinned":"1"}},
  {"address":"t3","agent":"bash","cwd":"/home/collie","where":"demo / shell"}
]}"#;
        let snap = parse_core_ls_json(sample, "default").unwrap();
        assert_eq!(snap.workspaces.len(), 2);
        assert_eq!(snap.panes.len(), 3);
        assert_eq!(snap.panes[0].workspace_id, "demo");
        assert_eq!(snap.panes[0].label.as_deref(), Some("api"));
        assert_eq!(snap.panes[1].agent_status, HerdrAgentStatus::Blocked);
        assert_eq!(snap.workspaces[1].agent_status, HerdrAgentStatus::Blocked);
        assert!(attach_command("t1").contains("herdr-core attach t1 --history 200"));
        assert!(attach_command("weird id").contains("'weird id'"));
        assert!(run_command(Some("pi"), Some("/tmp/proj"), Some("my-pi"))
            .contains("run --bg --json --name my-pi --cwd /tmp/proj -- pi"));
        assert_eq!(
            parse_run_address(r#"{"address":"t7","name":"my-pi"}"#).as_deref(),
            Some("t7")
        );
        assert!(pin_command("t1", true).contains("label t1 herdr.pinned=1"));
        assert!(pin_command("t1", false).contains("label t1 herdr.pinned=0"));
    }
}
