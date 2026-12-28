//! Collie v10 right-edge proportional thumb scrubber with colored status bulbs.

use makepad_widgets::*;

use crate::state::{SessionStatus, scrubber_zone};
use crate::theme::{AppearanceMode, Palette, ThemeId, resolve_palette};

#[derive(Clone, Debug, Default)]
pub enum EdgeScrubberAction {
    #[default]
    None,
    Scrub {
        index: usize,
        pct_start: u32,
        pct_end: u32,
    },
    Reorder {
        from: usize,
        to: usize,
    },
    Unpin {
        index: usize,
    },
    End,
}

/// Build a compact 3-character uppercase label for an Edge Scrubber zone.
/// Prefers alphanumeric chars from the session title, falling back to host prefix
/// when the title is too short (e.g. `"1"` on `"proxmox"` -> `"PR1"`).
pub fn short_scrubber_label(title: &str, host: &str) -> String {
    let t_chars: Vec<char> = title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if t_chars.len() >= 3 {
        return t_chars[..3].iter().collect();
    }
    let h_chars: Vec<char> = host
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if t_chars.is_empty() {
        return h_chars.into_iter().take(3).collect();
    }
    let mut out = Vec::with_capacity(3);
    let need_host = 3 - t_chars.len();
    out.extend(h_chars.into_iter().take(need_host));
    out.extend(t_chars);
    out.into_iter().take(3).collect()
}

#[derive(Script, ScriptHook, Widget)]
pub struct EdgeScrubber {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_quad: DrawColor,
    #[live]
    draw_text: DrawText,
    #[rust]
    area: Area,
    #[rust]
    statuses: Vec<SessionStatus>,
    #[rust]
    labels: Vec<String>,
    #[rust]
    active_index: usize,
    #[rust]
    scrubbing: bool,
    #[rust]
    drag_start_x: f64,
    #[rust]
    drag_start_y: f64,
    #[rust]
    drag_start_idx: usize,
    #[rust]
    unpin_armed: bool,
    #[rust]
    reorder_mode: bool,
    #[rust]
    hold_start: Option<std::time::Instant>,
    #[rust]
    palette: Option<Palette>,
}

impl EdgeScrubber {
    pub fn set_state(
        &mut self,
        cx: &mut Cx,
        statuses: Vec<SessionStatus>,
        labels: Vec<String>,
        active_index: usize,
        palette: Palette,
    ) {
        self.statuses = statuses;
        self.labels = labels;
        self.active_index = active_index;
        self.palette = Some(palette);
        self.draw_quad.redraw(cx);
        self.draw_text.redraw(cx);
        self.area.redraw(cx);
    }

    fn palette(&self) -> Palette {
        self.palette
            .unwrap_or_else(|| resolve_palette(ThemeId::Pi, AppearanceMode::Dark, true))
    }

    fn emit_for_y(&mut self, cx: &mut Cx, abs_y: f64) {
        let rect = self.area.rect(cx);
        if rect.size.y <= 1.0 || self.statuses.is_empty() {
            return;
        }
        let rel_y = (abs_y - rect.pos.y) / rect.size.y;
        if let Some((index, pct_start, pct_end)) = scrubber_zone(rel_y, self.statuses.len()) {
            self.active_index = index;
            self.draw_quad.redraw(cx);
            cx.widget_action(
                self.widget_uid(),
                EdgeScrubberAction::Scrub {
                    index,
                    pct_start,
                    pct_end,
                },
            );
        }
    }
}

impl Widget for EdgeScrubber {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        cx.begin_turtle(walk, self.layout);
        let rect = cx.turtle().rect();
        let pal = self.palette();

        // Subtle terminal-bg gutter behind the rail
        self.draw_quad.color = pal.term_bg;
        self.draw_quad.draw_abs(cx, rect);

        let track_w = if self.scrubbing { 26.0 } else { 24.0 };
        let pad_v = 10.0;
        let track_h = (rect.size.y - 2.0 * pad_v).max(24.0);
        let track_x = rect.pos.x + (rect.size.x - track_w - 2.0).max(1.0);
        let track_y = rect.pos.y + pad_v;

        // 1px hairline border frame
        self.draw_quad.color = if self.unpin_armed {
            pal.blocked
        } else if self.reorder_mode || self.scrubbing {
            pal.accent
        } else {
            pal.border_hi
        };
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: dvec2(track_x, track_y),
                size: dvec2(track_w, track_h),
            },
        );

        // Inner track fill
        self.draw_quad.color = if self.scrubbing {
            pal.surface2
        } else {
            pal.surface
        };
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: dvec2(track_x + 1.0, track_y + 1.0),
                size: dvec2((track_w - 2.0).max(1.0), (track_h - 2.0).max(1.0)),
            },
        );

        let count = self.statuses.len().max(1);
        let inner_pad = 3.0;
        let gap = 2.0;
        let usable_h = (track_h - 2.0 * inner_pad - gap * (count.saturating_sub(1) as f64)).max(8.0);
        let seg_h = usable_h / count as f64;
        let seg_w = (track_w - 4.0).max(4.0);

        for idx in 0..count {
            let status = self
                .statuses
                .get(idx)
                .copied()
                .unwrap_or(SessionStatus::Idle);
            let is_active = idx == self.active_index;
            let sy = track_y + inner_pad + idx as f64 * (seg_h + gap);

            if is_active || status == SessionStatus::Blocked {
                self.draw_quad.color = if status == SessionStatus::Blocked && !is_active {
                    vec4(pal.blocked.x, pal.blocked.y, pal.blocked.z, 0.22)
                } else {
                    pal.surface3
                };
                self.draw_quad.draw_abs(
                    cx,
                    Rect {
                        pos: dvec2(track_x + 2.0, sy),
                        size: dvec2(seg_w, seg_h.max(4.0)),
                    },
                );
            }

            // Status bulb inside each proportional zone
            let (bulb_sz, bulb_color) = match status {
                SessionStatus::Blocked => (6.0, pal.blocked),
                SessionStatus::Done => (5.5, pal.done),
                SessionStatus::Working => (5.0, pal.working),
                SessionStatus::Idle => (4.0, vec4(pal.idle.x, pal.idle.y, pal.idle.z, 0.55)),
            };
            let show_label = seg_h >= 24.0;
            let bulb_y = if show_label {
                sy + (seg_h - bulb_sz - 12.0) * 0.5
            } else {
                sy + (seg_h - bulb_sz) * 0.5
            };
            self.draw_quad.color = bulb_color;
            self.draw_quad.draw_abs(
                cx,
                Rect {
                    pos: dvec2(track_x + (track_w - bulb_sz) * 0.5, bulb_y),
                    size: dvec2(bulb_sz, bulb_sz),
                },
            );
            if show_label
                && let Some(label) = self.labels.get(idx)
                && !label.is_empty()
            {
                self.draw_text.color = if is_active { pal.text } else { pal.muted };
                self.draw_text.draw_abs(
                    cx,
                    dvec2(track_x + 3.0, bulb_y + bulb_sz + 3.0),
                    label,
                );
            }
        }

        cx.end_turtle_with_area(&mut self.area);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.area) {
            Hit::FingerDown(e) => {
                self.scrubbing = true;
                self.drag_start_x = e.abs.x;
                self.drag_start_y = e.abs.y;
                self.unpin_armed = false;
                self.reorder_mode = false;
                self.hold_start = Some(std::time::Instant::now());
                self.emit_for_y(cx, e.abs.y);
                self.drag_start_idx = self.active_index;
            }
            Hit::FingerMove(e) if self.scrubbing => {
                let pull_left = self.drag_start_x - e.abs.x;
                let now_unpin = pull_left >= 32.0;
                if now_unpin != self.unpin_armed {
                    self.unpin_armed = now_unpin;
                    self.draw_quad.redraw(cx);
                }
                if self.unpin_armed {
                    self.hold_start = None;
                    return;
                }
                // Enter reorder mode after a steady 1.0s hold (<= 14px wobble) so it feels
                // easy to trigger intentionally without firing during fast scrubbing.
                let moved = (e.abs.x - self.drag_start_x).abs() > 14.0
                    || (e.abs.y - self.drag_start_y).abs() > 14.0;
                if !self.reorder_mode && moved {
                    self.hold_start = None;
                }
                let held_long = self
                    .hold_start
                    .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(1000));
                if held_long && !self.reorder_mode {
                    self.reorder_mode = true;
                    self.draw_quad.redraw(cx);
                }
                let rect = self.area.rect(cx);
                if rect.size.y > 1.0 && !self.statuses.is_empty() {
                    let rel_y = (e.abs.y - rect.pos.y) / rect.size.y;
                    if let Some((index, _, _)) = scrubber_zone(rel_y, self.statuses.len())
                        && self.reorder_mode
                    {
                        if index != self.drag_start_idx {
                            let from = self.drag_start_idx;
                            self.drag_start_idx = index;
                            self.active_index = index;
                            cx.widget_action(
                                self.widget_uid(),
                                EdgeScrubberAction::Reorder { from, to: index },
                            );
                        }
                        return;
                    }
                }
                self.emit_for_y(cx, e.abs.y);
            }
            Hit::FingerUp(_) if self.scrubbing => {
                let do_unpin = self.unpin_armed;
                let unpin_idx = self.drag_start_idx;
                self.scrubbing = false;
                self.unpin_armed = false;
                self.reorder_mode = false;
                self.hold_start = None;
                self.draw_quad.redraw(cx);
                if do_unpin {
                    cx.widget_action(
                        self.widget_uid(),
                        EdgeScrubberAction::Unpin { index: unpin_idx },
                    );
                }
                cx.widget_action(self.widget_uid(), EdgeScrubberAction::End);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_compact_three_letter_scrubber_labels() {
        assert_eq!(short_scrubber_label("collie", "lappy"), "COL");
        assert_eq!(short_scrubber_label("ssh-shell", "proxmox"), "SSH");
        assert_eq!(short_scrubber_label("1", "proxmox"), "PR1");
        assert_eq!(short_scrubber_label("pi", "lappy"), "LPI");
        assert_eq!(short_scrubber_label("", "router"), "ROU");
    }
}
