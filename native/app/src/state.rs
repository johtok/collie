//! Collie v10 UI state, Nerd Font quick replies, Termux extra keys, and session modeling.

use std::collections::HashMap;

use collie_core::{
    HERDR_PINNED_LABEL, HerdrAgentStatus, HostFreshness, HostStateSnapshot, Status, herdr_shell_id,
};

pub const COLLIE_LOGO_ASCII: &str = "=\\__)\n \" \"";

/// Nerd Font glyphs (CaskaydiaMono Nerd Font Mono).
#[allow(dead_code)]
pub mod nf {
    pub const CHECK: &str = "\u{f00c}";
    pub const TIMES: &str = "\u{f00d}";
    pub const LIGHTBULB: &str = "\u{f0eb}";
    pub const FLASK: &str = "\u{f0c3}";
    pub const GIT_BRANCH: &str = "\u{e725}";
    pub const PAUSE: &str = "\u{f04c}";
    pub const TRASH: &str = "\u{f1f8}";
    pub const PLUS: &str = "\u{f067}";
    pub const KEY: &str = "\u{f084}";
    pub const SERVER: &str = "\u{f233}";
    pub const TERMINAL: &str = "\u{f120}";
    pub const PAINT: &str = "\u{f1fc}";
    pub const BOLT: &str = "\u{f0e7}";
    pub const COG: &str = "\u{f013}";
    pub const PIN: &str = "\u{f08d}";
    pub const SYSTEM: &str = "\u{f042}";
    pub const DARK: &str = "\u{f186}";
    pub const LIGHT: &str = "\u{f185}";
    pub const LOCK: &str = "\u{f023}";
    pub const EDIT: &str = "\u{f044}";
    pub const COPY: &str = "\u{f0c5}";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Terminal,
    AddPc,
    Keys,
    QuickReplies,
    Themes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Working,
    Blocked,
    Done,
    Idle,
}

impl SessionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Blocked => "blocked",
            Self::Done => "done",
            Self::Idle => "idle",
        }
    }

    /// Needs-you priority: blocked first, then done, working, idle.
    pub fn priority(self) -> u8 {
        match self {
            Self::Blocked => 0,
            Self::Done => 1,
            Self::Working => 2,
            Self::Idle => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HerdrSpaceItem {
    pub workspace_id: String,
    pub label: String,
    pub pane_count: usize,
    pub focused: bool,
    pub status: SessionStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionItem {
    pub id: String,
    pub host_label: String,
    pub title: String,
    pub harness: String,
    pub workspace: String,
    pub workspace_id: Option<String>,
    pub herdr_terminal_id: Option<String>,
    pub status: SessionStatus,
    pub is_live_ssh: bool,
    pub herdr_pinned: bool,
    pub focused: bool,
    pub pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickReply {
    pub icon: String,
    pub label: String,
    pub text: String,
    pub auto_send: bool,
}

impl QuickReply {
    pub fn chip_text(&self) -> String {
        if self.label.is_empty() {
            self.icon.clone()
        } else {
            format!("{} {}", self.icon, self.label)
        }
    }
}

pub fn default_quick_replies() -> Vec<QuickReply> {
    vec![
        QuickReply {
            icon: nf::CHECK.into(),
            label: "y".into(),
            text: "y".into(),
            auto_send: true,
        },
        QuickReply {
            icon: nf::TIMES.into(),
            label: "n".into(),
            text: "n".into(),
            auto_send: true,
        },
        QuickReply {
            icon: nf::LIGHTBULB.into(),
            label: "explain".into(),
            text: "Explain what you are about to do and why before running that.".into(),
            auto_send: true,
        },
        QuickReply {
            icon: nf::FLASK.into(),
            label: "tests".into(),
            text: "Run the test suite and fix any failures.".into(),
            auto_send: true,
        },
        QuickReply {
            icon: nf::GIT_BRANCH.into(),
            label: "diff".into(),
            text: "Summarize the changes you made in 3 concise bullet points.".into(),
            auto_send: true,
        },
        QuickReply {
            icon: nf::PAUSE.into(),
            label: "wait".into(),
            text: "Pause and wait for my next instruction before making more edits.".into(),
            auto_send: true,
        },
        QuickReply {
            icon: nf::TRASH.into(),
            label: "clean".into(),
            text: "Clean up temporary files, format, and check git status.".into(),
            auto_send: false,
        },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModifierState {
    #[default]
    Off,
    Latched,
    Locked,
}

impl ModifierState {
    pub fn tap(self, is_double_tap: bool) -> Self {
        if is_double_tap {
            match self {
                Self::Locked => Self::Off,
                Self::Off | Self::Latched => Self::Locked,
            }
        } else {
            match self {
                Self::Off => Self::Latched,
                Self::Latched | Self::Locked => Self::Off,
            }
        }
    }

    pub fn consume_one_shot(self) -> Self {
        match self {
            Self::Latched => Self::Off,
            other => other,
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::Off)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TermuxModifiers {
    pub ctrl: ModifierState,
    pub alt: ModifierState,
}

impl TermuxModifiers {
    pub fn apply_to_ascii(&mut self, ch: u8) -> Vec<u8> {
        let ctrl = self.ctrl.is_active();
        let alt = self.alt.is_active();
        self.ctrl = self.ctrl.consume_one_shot();
        self.alt = self.alt.consume_one_shot();

        let base = if ctrl {
            match ch {
                b'a'..=b'z' => ch - b'a' + 1,
                b'A'..=b'Z' => ch - b'A' + 1,
                b'[' => 0x1b,
                b'\\' => 0x1c,
                b']' => 0x1d,
                b'^' => 0x1e,
                b'_' => 0x1f,
                b' ' => 0x00,
                _ => ch,
            }
        } else {
            ch
        };

        if alt {
            vec![0x1b, base]
        } else {
            vec![base]
        }
    }
}

pub fn sanitize_label(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect()
}

fn map_agent_status(status: HerdrAgentStatus) -> SessionStatus {
    match status {
        HerdrAgentStatus::Working => SessionStatus::Working,
        HerdrAgentStatus::Blocked => SessionStatus::Blocked,
        HerdrAgentStatus::Done => SessionStatus::Done,
        HerdrAgentStatus::Idle | HerdrAgentStatus::Unknown => SessionStatus::Idle,
    }
}

fn has_pinned_label(labels: Option<&HashMap<String, String>>) -> bool {
    labels
        .and_then(|m| m.get(HERDR_PINNED_LABEL))
        .is_some_and(|v| !v.trim().is_empty() && v.trim() != "0" && v.trim() != "false")
}

/// Build the live session inventory, Herdr spaces list, and status summary from the active SSH
/// connection and optional Herdr snapshot.
pub fn build_session_items(
    host_label: &str,
    ssh_status: Status,
    herdr_enabled: bool,
    herdr: Option<HostStateSnapshot>,
) -> (Vec<SessionItem>, Vec<HerdrSpaceItem>, String) {
    let ssh_item_status = match ssh_status {
        Status::Connecting | Status::Reconnecting => SessionStatus::Working,
        Status::Ready => SessionStatus::Done,
        Status::VerifyHostKey => SessionStatus::Blocked,
        Status::Closed(_) => SessionStatus::Idle,
    };
    let make_ssh_fallback = |pinned: bool| SessionItem {
        id: collie_core::DEFAULT_SHELL_ID.into(),
        host_label: host_label.into(),
        title: "ssh-shell".into(),
        harness: "sh".into(),
        workspace: "~".into(),
        workspace_id: None,
        herdr_terminal_id: None,
        status: ssh_item_status,
        is_live_ssh: true,
        herdr_pinned: false,
        focused: false,
        pinned,
    };

    if !herdr_enabled {
        return (
            vec![make_ssh_fallback(true)],
            Vec::new(),
            "plain ssh · herdr off".into(),
        );
    }

    let Some(state) = herdr else {
        return (
            vec![make_ssh_fallback(true)],
            Vec::new(),
            "connecting to herdr…".into(),
        );
    };
    let Some(snapshot) = state.snapshot else {
        let note = if let Some(err) = state.error.as_deref() {
            let short = sanitize_label(err, 42);
            format!("herdr unavailable ({short}) · ssh shell")
        } else {
            "reading herdr…".into()
        };
        return (vec![make_ssh_fallback(true)], Vec::new(), note);
    };

    let mut panes_by_ws = HashMap::<&str, Vec<_>>::new();
    for pane in &snapshot.panes {
        panes_by_ws
            .entry(pane.workspace_id.as_str())
            .or_default()
            .push(pane);
    }
    let agents: HashMap<&str, _> = snapshot
        .agents
        .iter()
        .map(|a| (a.pane_id.as_str(), a))
        .collect();

    let mut spaces = Vec::new();
    let mut herdr_items = Vec::new();

    for ws in &snapshot.workspaces {
        let ws_label = {
            let clean = sanitize_label(&ws.label, 28);
            if clean.is_empty() {
                format!("space {}", ws.number as i64)
            } else {
                clean
            }
        };
        let ws_panes = panes_by_ws
            .remove(ws.workspace_id.as_str())
            .unwrap_or_default();
        spaces.push(HerdrSpaceItem {
            workspace_id: ws.workspace_id.clone(),
            label: ws_label.clone(),
            pane_count: ws_panes.len(),
            focused: ws.focused,
            status: map_agent_status(ws.agent_status),
        });
        for pane in ws_panes {
            let title = pane
                .label
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| pane.title.as_deref().filter(|s| !s.trim().is_empty()))
                .or_else(|| {
                    pane.terminal_title_stripped
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                })
                .or_else(|| {
                    pane.terminal_title
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                })
                .unwrap_or("pane");
            let agent = agents.get(pane.pane_id.as_str());
            let harness = pane
                .display_agent
                .as_deref()
                .or(agent.and_then(|a| a.agent.as_deref()))
                .or(pane.agent.as_deref())
                .unwrap_or("sh");
            let status = map_agent_status(agent.map_or(pane.agent_status, |a| a.agent_status));
            let herdr_pinned = has_pinned_label(pane.state_labels.as_ref())
                || has_pinned_label(agent.and_then(|a| a.state_labels.as_ref()));
            let focused = pane.focused
                || snapshot.focused_pane_id.as_deref() == Some(pane.pane_id.as_str());
            let term_id = if pane.terminal_id.trim().is_empty() {
                pane.pane_id.clone()
            } else {
                pane.terminal_id.clone()
            };
            herdr_items.push(SessionItem {
                id: herdr_shell_id(&term_id),
                host_label: host_label.into(),
                title: sanitize_label(title, 36),
                harness: sanitize_label(harness, 16),
                workspace: ws_label.clone(),
                workspace_id: Some(ws.workspace_id.clone()),
                herdr_terminal_id: Some(term_id),
                status,
                is_live_ssh: false,
                herdr_pinned,
                focused,
                pinned: herdr_pinned,
            });
        }
    }

    // Catch any panes whose workspace_id wasn't in snapshot.workspaces
    for (ws_id, ws_panes) in panes_by_ws {
        for pane in ws_panes {
            let title = pane
                .label
                .as_deref()
                .or(pane.title.as_deref())
                .unwrap_or("pane");
            let agent = agents.get(pane.pane_id.as_str());
            let harness = pane
                .display_agent
                .as_deref()
                .or(agent.and_then(|a| a.agent.as_deref()))
                .or(pane.agent.as_deref())
                .unwrap_or("sh");
            let status = map_agent_status(agent.map_or(pane.agent_status, |a| a.agent_status));
            let herdr_pinned = has_pinned_label(pane.state_labels.as_ref())
                || has_pinned_label(agent.and_then(|a| a.state_labels.as_ref()));
            let focused = pane.focused
                || snapshot.focused_pane_id.as_deref() == Some(pane.pane_id.as_str());
            let term_id = if pane.terminal_id.trim().is_empty() {
                pane.pane_id.clone()
            } else {
                pane.terminal_id.clone()
            };
            herdr_items.push(SessionItem {
                id: herdr_shell_id(&term_id),
                host_label: host_label.into(),
                title: sanitize_label(title, 36),
                harness: sanitize_label(harness, 16),
                workspace: sanitize_label(ws_id, 24),
                workspace_id: Some(ws_id.to_owned()),
                herdr_terminal_id: Some(term_id),
                status,
                is_live_ssh: false,
                herdr_pinned,
                focused,
                pinned: herdr_pinned,
            });
        }
    }

    // Put Herdr-pinned sessions first, then prioritize Needs-You (blocked > done > working > idle),
    // keeping focused items ahead within the same tier.
    herdr_items.sort_by_key(|item| (!item.herdr_pinned, item.status.priority(), !item.focused));
    // If Herdr has panes and none are explicitly pinned yet, auto-pin up to 6 for the scrubber.
    if !herdr_items.is_empty() && !herdr_items.iter().any(|i| i.pinned) {
        for item in herdr_items.iter_mut().take(6) {
            item.pinned = true;
        }
    }

    let herdr_count = herdr_items.len();
    let pinned_count = herdr_items.iter().filter(|i| i.herdr_pinned).count();
    let mut items = herdr_items;
    items.push(make_ssh_fallback(herdr_count == 0));

    let summary = if state.freshness == HostFreshness::Fresh {
        if pinned_count > 0 {
            format!(
                "herdr live · {} space{} · {} session{} ({} pinned)",
                spaces.len(),
                if spaces.len() == 1 { "" } else { "s" },
                herdr_count,
                if herdr_count == 1 { "" } else { "s" },
                pinned_count,
            )
        } else {
            format!(
                "herdr live · {} space{} · {} session{}",
                spaces.len(),
                if spaces.len() == 1 { "" } else { "s" },
                herdr_count,
                if herdr_count == 1 { "" } else { "s" },
            )
        }
    } else if herdr_count > 0 {
        format!("herdr cached · {herdr_count} sessions")
    } else {
        "herdr · waiting…".into()
    };
    (items, spaces, summary)
}

/// Compute proportional scrubber zone index and `[start_pct, end_pct]` for a normalized `0.0..=1.0` y position.
pub fn scrubber_zone(rel_y: f64, count: usize) -> Option<(usize, u32, u32)> {
    if count == 0 {
        return None;
    }
    let clamped = rel_y.clamp(0.0, 0.9999);
    let idx = ((clamped * count as f64).floor() as usize).min(count - 1);
    let p0 = ((idx as f64 / count as f64) * 100.0).round() as u32;
    let p1 = (((idx + 1) as f64 / count as f64) * 100.0).round() as u32;
    Some((idx, p0, p1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_replies_start_with_y_n_explain_using_nerd_font_icons() {
        let replies = default_quick_replies();
        assert_eq!(replies[0].label, "y");
        assert_eq!(replies[0].icon, nf::CHECK);
        assert_eq!(replies[1].label, "n");
        assert_eq!(replies[1].icon, nf::TIMES);
        assert_eq!(replies[2].label, "explain");
        assert_eq!(replies[2].icon, nf::LIGHTBULB);
        assert!(replies[0].auto_send);
        assert!(!replies.last().unwrap().auto_send);
    }

    #[test]
    fn termux_modifiers_latch_lock_and_encode_ctrl_alt() {
        let mut mods = TermuxModifiers::default();
        mods.ctrl = mods.ctrl.tap(false);
        assert_eq!(mods.ctrl, ModifierState::Latched);
        assert_eq!(mods.apply_to_ascii(b'c'), vec![0x03]);
        assert_eq!(mods.ctrl, ModifierState::Off);

        mods.ctrl = mods.ctrl.tap(true);
        assert_eq!(mods.ctrl, ModifierState::Locked);
        assert_eq!(mods.apply_to_ascii(b'l'), vec![0x0c]);
        assert_eq!(mods.ctrl, ModifierState::Locked);

        mods.alt = mods.alt.tap(false);
        assert_eq!(mods.apply_to_ascii(b'd'), vec![0x1b, 0x04]);
        assert_eq!(mods.alt, ModifierState::Off);
    }

    #[test]
    fn scrubber_maps_proportional_vertical_zones() {
        assert_eq!(scrubber_zone(0.0, 4), Some((0, 0, 25)));
        assert_eq!(scrubber_zone(0.30, 4), Some((1, 25, 50)));
        assert_eq!(scrubber_zone(0.70, 4), Some((2, 50, 75)));
        assert_eq!(scrubber_zone(1.0, 4), Some((3, 75, 100)));
        assert_eq!(scrubber_zone(0.5, 0), None);
    }

    #[test]
    fn session_status_priority_puts_blocked_first() {
        assert!(SessionStatus::Blocked.priority() < SessionStatus::Done.priority());
        assert!(SessionStatus::Done.priority() < SessionStatus::Working.priority());
        assert!(SessionStatus::Working.priority() < SessionStatus::Idle.priority());
    }
}
