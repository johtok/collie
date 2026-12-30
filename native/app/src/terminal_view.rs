//! Collie GPU terminal widget (multi-shell Alacritty grids + bundled Nerd Font + pinch-to-zoom + IME).

use std::collections::HashMap;

use collie_core::{DEFAULT_SHELL_ID, Geometry, Session, Status};
use makepad_widgets::makepad_platform::event::TouchState;
use makepad_widgets::makepad_platform::ime::{
    AutoCapitalize, AutoCorrect, SoftKeyboardConfig, TextInputConfig,
};
use makepad_widgets::*;
use collie_terminal::{Color, Flags, NamedColor, Terminal};

use crate::ime::ImeBuffer;
use crate::state::TermuxModifiers;
use crate::theme::{AppearanceMode, Palette, ThemeId, resolve_palette};

pub const DEFAULT_FONT_SIZE: f64 = 10.8;
pub const MIN_FONT_SIZE: f64 = 3.5;
pub const MAX_FONT_SIZE: f64 = 22.0;
const PAD: f64 = 8.0;

#[derive(Clone, Debug, Default)]
pub enum TerminalViewAction {
    Zoom {
        font_size: f64,
        cols: u32,
        rows: u32,
    },
    OpenUrl(String),
    CursorMode(bool),
    #[default]
    None,
}

pub fn clamp_font_size(size: f64) -> f64 {
    if !size.is_finite() {
        DEFAULT_FONT_SIZE
    } else {
        size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
    }
}

/// Strictly proportional cell height so zooming always scales columns AND rows
/// diagonally together across the full `MIN_FONT_SIZE..=MAX_FONT_SIZE` range.
pub fn cell_height_for(font_size: f64) -> f64 {
    clamp_font_size(font_size) * 1.48
}

pub fn scale_pinch_font_size(start_size: f64, start_dist: f64, current_dist: f64) -> f64 {
    if start_dist <= 1.0 || current_dist <= 1.0 {
        return clamp_font_size(start_size);
    }
    clamp_font_size(start_size * (current_dist / start_dist))
}

#[derive(Script, ScriptHook, Widget)]
pub struct TerminalView {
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
    pub background: DrawColor,
    #[live]
    pub text: DrawText,
    #[rust]
    area: Area,
    #[rust]
    pub terminals: HashMap<String, Terminal>,
    #[rust]
    pub active_shell_id: String,
    #[rust]
    pub session: Option<Session>,
    #[rust]
    pub geometry: Geometry,
    #[rust]
    pub sent_geometries: HashMap<String, Geometry>,
    #[rust]
    pending_resize: Option<(String, Geometry, std::time::Instant)>,
    #[rust]
    font_size_pt: f64,
    #[rust]
    last_cell_w: f64,
    #[rust]
    pinch_start_dist: Option<f64>,
    #[rust]
    pinch_start_size: f64,
    #[rust]
    pinch_suppress_tap: bool,
    #[rust]
    drag_y: Option<f64>,
    #[rust]
    cursor_hold_timer: Timer,
    #[rust]
    cursor_drag_active: bool,
    #[rust]
    cursor_drag_pos: Option<DVec2>,
    #[rust]
    cursor_drag_suppress_tap: bool,
    #[rust]
    pub input_error: Option<&'static str>,
    #[rust]
    pub more_output: bool,
    #[rust]
    pub ime: ImeBuffer,
    #[rust]
    pub modifiers: TermuxModifiers,
    #[rust]
    pub modifiers_changed: bool,
    #[rust]
    palette: Option<Palette>,
}

impl Widget for TerminalView {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        cx.begin_turtle(walk, self.layout);
        let rect = cx.turtle().rect();
        let pal = self.palette();
        let font_size = self.current_font_size();
        let cell_h = cell_height_for(font_size);
        self.text.text_style.font_size = font_size as f32;

        let cell_w = self
            .text
            .prepare_single_line_run(cx, "M")
            .and_then(|run| {
                run.glyphs
                    .first()
                    .map(|glyph| f64::from(glyph.advance_in_lpxs))
            })
            .filter(|width| *width > 0.0)
            .unwrap_or(font_size * 0.60);
        self.last_cell_w = cell_w;
        let cols = (((rect.size.x - 2.0 * PAD) / cell_w).floor() as usize).min(400);
        let rows = (((rect.size.y - 2.0 * PAD) / cell_h).floor() as usize).min(300);
        // Ignore degenerate transient layout frames (e.g. hidden view or mid-animation)
        // so full-screen TUIs like agy don't flash or rescale to tiny dimensions.
        if cols >= 10 && rows >= 4 {
            let dpi = cx.current_dpi_factor();
            let next_geom = Geometry {
                cols: cols as u32,
                rows: rows as u32,
                cell_width: (cell_w * dpi).round() as u32,
                cell_height: (cell_h * dpi).round() as u32,
            };
            let local_changed =
                self.geometry.cols != next_geom.cols || self.geometry.rows != next_geom.rows;
            self.geometry = next_geom;
            if local_changed {
                self.active_terminal_mut().resize(cols, rows);
            }
            self.send_geometry();
        }

        self.background.color = pal.term_bg;
        self.background.draw_abs(cx, rect);
        let origin = rect.pos + dvec2(PAD, PAD);
        let active_id = self.shell_id().to_owned();
        if let Some(term) = self.terminals.get(&active_id) {
            let mut grid = vec![vec![' '; cols]; rows];
            let mut wrapped = vec![false; rows];
            let cells = term
                .visible_cells()
                .filter(|cell| cell.row < rows && cell.col < cols);
            for cell in cells {
                if cell.col + 1 == cols && cell.flags.contains(Flags::WRAPLINE) {
                    wrapped[cell.row] = true;
                }
                if cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
                {
                    continue;
                }
                grid[cell.row][cell.col] = cell.ch;
                let pos = origin + dvec2(cell.col as f64 * cell_w, cell.row as f64 * cell_h);
                let mut fg = color(cell.fg, pal);
                let mut bg = color(cell.bg, pal);
                if cell.flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if bg != pal.term_bg {
                    self.background.color = bg;
                    let width = if cell.flags.contains(Flags::WIDE_CHAR) {
                        cell_w * 2.0
                    } else {
                        cell_w
                    };
                    self.background.draw_abs(
                        cx,
                        Rect {
                            pos,
                            size: dvec2(width, cell_h),
                        },
                    );
                }
                if !cell.flags.contains(Flags::HIDDEN)
                    && (!(cell.ch.is_whitespace()
                        || cell.ch == '\0'
                        || matches!(cell.ch, '\u{200b}' | '\u{feff}' | '\u{2060}'))
                        || !cell.combining.is_empty())
                {
                    self.text.color = fg;
                    let mut encoded = [0; 4];
                    let ch = cell.ch.encode_utf8(&mut encoded);
                    if cell.combining.is_empty() {
                        self.text.draw_abs(cx, pos, ch);
                    } else {
                        let mut glyph = String::from(ch);
                        glyph.extend(cell.combining);
                        self.text.draw_abs(cx, pos, &glyph);
                    }
                }
            }
            // Subtle underline under tappable http(s):// links in visible terminal output
            let ul_h = (cell_h * 0.08).clamp(0.8, 1.5);
            let links = extract_terminal_links(&grid, &wrapped);
            if !links.is_empty() {
                self.background.color = vec4(pal.accent.x, pal.accent.y, pal.accent.z, 0.72);
                for link in links {
                    for (r, c_start, c_end) in link.row_spans(cols) {
                        self.background.draw_abs(
                            cx,
                            Rect {
                                pos: origin
                                    + dvec2(
                                        c_start as f64 * cell_w,
                                        (r + 1) as f64 * cell_h - ul_h,
                                    ),
                                size: dvec2((c_end - c_start + 1) as f64 * cell_w, ul_h),
                            },
                        );
                    }
                }
            }
            if let Some((col, row)) = term
                .cursor()
                .filter(|(col, row)| *col < cols && *row < rows)
            {
                let cur_h = (cell_h * 0.14).clamp(1.0, 2.5);
                self.background.color = pal.accent;
                self.background.draw_abs(
                    cx,
                    Rect {
                        pos: origin
                            + dvec2(
                                col as f64 * cell_w,
                                (row + 1) as f64 * cell_h - cur_h - 0.5,
                            ),
                        size: dvec2(cell_w, cur_h),
                    },
                );
            }
        }
        cx.end_turtle_with_area(&mut self.area);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        // Long-press on terminal activates 4-way drag-to-move-cursor mode.
        if self.cursor_hold_timer.is_event(event).is_some() {
            if self.pinch_start_dist.is_none() && self.cursor_drag_pos.is_some() {
                self.cursor_drag_active = true;
                self.cursor_drag_suppress_tap = true;
                self.drag_y = None;
                cx.widget_action(self.widget_uid(), TerminalViewAction::CursorMode(true));
            }
            return;
        }

        // Multi-touch pinch-to-zoom (uniformly scales terminal font size, columns, AND rows)
        if let Event::TouchUpdate(te) = event {
            let rect = self.area.rect(cx);
            let active: Vec<Vec2d> = te
                .touches
                .iter()
                .filter(|t| {
                    matches!(
                        t.state,
                        TouchState::Start | TouchState::Move | TouchState::Stable
                    )
                })
                .map(|t| t.abs)
                .collect();
            let in_terminal = self.pinch_start_dist.is_some()
                || active.iter().any(|p| rect.contains(*p));
            if active.len() >= 2 && in_terminal {
                let dist = (active[0] - active[1]).length();
                if let Some(start_dist) = self.pinch_start_dist {
                    let next = scale_pinch_font_size(self.pinch_start_size, start_dist, dist);
                    if (next - self.current_font_size()).abs() >= 0.12 {
                        self.set_font_size_and_emit(cx, next);
                    }
                } else if dist >= 12.0 {
                    self.pinch_start_dist = Some(dist);
                    self.pinch_start_size = self.current_font_size();
                    self.pinch_suppress_tap = true;
                    self.drag_y = None;
                    cx.stop_timer(self.cursor_hold_timer);
                    if self.cursor_drag_active {
                        self.cursor_drag_active = false;
                        cx.widget_action(self.widget_uid(), TerminalViewAction::CursorMode(false));
                    }
                    self.cursor_drag_pos = None;
                }
                return;
            } else if self.pinch_start_dist.is_some() {
                self.pinch_start_dist = None;
            }
        }

        let cell_h = cell_height_for(self.current_font_size());
        let cell_w = self.last_cell_w.max(self.current_font_size() * 0.6);
        match event.hits(cx, self.area) {
            Hit::FingerDown(e) => {
                if self.pinch_start_dist.is_none() {
                    self.drag_y = Some(e.abs.y);
                    self.cursor_drag_pos = Some(e.abs);
                    self.cursor_drag_active = false;
                    self.cursor_drag_suppress_tap = false;
                    self.cursor_hold_timer = cx.start_timeout(0.30);
                }
            }
            Hit::FingerMove(e) => {
                if self.pinch_start_dist.is_some() {
                    self.drag_y = None;
                    cx.stop_timer(self.cursor_hold_timer);
                    return;
                }
                if self.cursor_drag_active {
                    if let Some(mut pos) = self.cursor_drag_pos {
                        let dx = e.abs.x - pos.x;
                        let dy = e.abs.y - pos.y;
                        let steps_x = (dx / cell_w) as i32;
                        let steps_y = (dy / cell_h) as i32;
                        if steps_x != 0 {
                            pos.x += f64::from(steps_x) * cell_w;
                            let code = if steps_x > 0 { b'C' } else { b'D' };
                            let seq = self.cursor_key(code).to_vec();
                            let mut out = Vec::with_capacity(seq.len() * steps_x.unsigned_abs() as usize);
                            for _ in 0..steps_x.unsigned_abs() {
                                out.extend_from_slice(&seq);
                            }
                            self.send_input(out);
                        }
                        if steps_y != 0 {
                            pos.y += f64::from(steps_y) * cell_h;
                            let code = if steps_y > 0 { b'B' } else { b'A' };
                            let seq = self.cursor_key(code).to_vec();
                            let mut out = Vec::with_capacity(seq.len() * steps_y.unsigned_abs() as usize);
                            for _ in 0..steps_y.unsigned_abs() {
                                out.extend_from_slice(&seq);
                            }
                            self.send_input(out);
                        }
                        self.cursor_drag_pos = Some(pos);
                    }
                    return;
                }
                // Quick horizontal drag immediately scrubs cursor left/right without waiting for hold.
                if let Some(start) = self.cursor_drag_pos {
                    let dx = e.abs.x - start.x;
                    let dy = e.abs.y - start.y;
                    if dx.abs() >= cell_w.max(10.0) && dx.abs() > dy.abs() * 1.6 {
                        cx.stop_timer(self.cursor_hold_timer);
                        self.drag_y = None;
                        self.cursor_drag_active = true;
                        self.cursor_drag_suppress_tap = true;
                        let steps_x = (dx / cell_w) as i32;
                        if steps_x != 0 {
                            self.cursor_drag_pos = Some(dvec2(start.x + f64::from(steps_x) * cell_w, e.abs.y));
                            let code = if steps_x > 0 { b'C' } else { b'D' };
                            let seq = self.cursor_key(code).to_vec();
                            let mut out = Vec::with_capacity(seq.len() * steps_x.unsigned_abs() as usize);
                            for _ in 0..steps_x.unsigned_abs() {
                                out.extend_from_slice(&seq);
                            }
                            self.send_input(out);
                        }
                        cx.widget_action(self.widget_uid(), TerminalViewAction::CursorMode(true));
                        return;
                    }
                }
                if let Some(y) = &mut self.drag_y {
                    let lines = ((e.abs.y - *y) / cell_h) as i32;
                    if lines != 0 {
                        cx.stop_timer(self.cursor_hold_timer);
                        self.cursor_drag_pos = None;
                        *y += f64::from(lines) * cell_h;
                        self.scroll_active(cx, lines, e.abs);
                    }
                }
            }
            Hit::FingerUp(e) => {
                cx.stop_timer(self.cursor_hold_timer);
                self.drag_y = None;
                self.cursor_drag_pos = None;
                let was_cursor_drag = self.cursor_drag_active || self.cursor_drag_suppress_tap;
                if self.cursor_drag_active {
                    self.cursor_drag_active = false;
                    cx.widget_action(self.widget_uid(), TerminalViewAction::CursorMode(false));
                }
                self.cursor_drag_suppress_tap = false;
                if self.pinch_suppress_tap {
                    self.pinch_suppress_tap = false;
                    return;
                }
                if was_cursor_drag {
                    return;
                }
                let tap_slop = cell_h.max(18.0);
                if e.is_over
                    && (e.abs.y - e.abs_start.y).abs() < tap_slop
                    && (e.abs.x - e.abs_start.x).abs() < tap_slop
                {
                    if let Some(url) = self.link_at_point(cx, e.abs) {
                        cx.widget_action(self.widget_uid(), TerminalViewAction::OpenUrl(url));
                    } else if self
                        .session
                        .as_ref()
                        .is_some_and(|s| matches!(s.status(), Status::Ready | Status::Reconnecting))
                    {
                        self.focus_for_ime(cx, true);
                    }
                }
            }
            Hit::FingerScroll(e) => {
                let lines = (e.scroll.y / cell_h).abs().ceil() as i32;
                let delta = if e.scroll.y < 0.0 { lines } else { -lines };
                self.scroll_active(cx, delta, e.abs);
            }
            Hit::TextInput(e) if e.full_state_sync.is_some() => {
                let Some(state) = e.full_state_sync else {
                    return;
                };
                match self.ime.update(&state.text, state.composition.is_some()) {
                    Ok(edit) => {
                        let bytes = self.apply_modifiers_if_single(edit.bytes);
                        self.send_input(bytes);
                        if edit.rebase {
                            self.ime = ImeBuffer::default();
                            self.sync_ime(cx);
                        }
                    }
                    Err(error) => {
                        self.input_error = Some(error);
                        SignalToUI::set_ui_signal();
                        self.sync_ime(cx);
                    }
                }
            }
            Hit::TextInput(e) if e.composition.is_none() => {
                let text = if e.was_paste {
                    self.active_terminal_mut().prepare_paste(&e.input)
                } else {
                    let raw: Vec<u8> = e
                        .input
                        .chars()
                        .filter(|c| !c.is_control())
                        .collect::<String>()
                        .into_bytes();
                    self.apply_modifiers_if_single(raw)
                };
                self.send_input(text);
            }
            Hit::KeyDown(e) => {
                let ctrl = e.modifiers.control || self.modifiers.ctrl.is_active();
                let alt = e.modifiers.alt || self.modifiers.alt.is_active();
                if ctrl && matches!(e.key_code, KeyCode::Equals | KeyCode::NumpadAdd) {
                    self.zoom_by(cx, 1.0);
                    return;
                }
                if ctrl && matches!(e.key_code, KeyCode::Minus | KeyCode::NumpadSubtract) {
                    self.zoom_by(cx, -1.0);
                    return;
                }
                let bytes: Vec<u8> = match (e.key_code, ctrl) {
                    (KeyCode::ReturnKey, _) => b"\r".to_vec(),
                    (KeyCode::Backspace, _) => b"\x7f".to_vec(),
                    (KeyCode::Escape, _) => b"\x1b".to_vec(),
                    (KeyCode::Tab, _) => b"\t".to_vec(),
                    (KeyCode::Delete, _) => b"\x1b[3~".to_vec(),
                    (KeyCode::Home, _) => b"\x1b[H".to_vec(),
                    (KeyCode::End, _) => b"\x1b[F".to_vec(),
                    (KeyCode::PageUp, _) => b"\x1b[5~".to_vec(),
                    (KeyCode::PageDown, _) => b"\x1b[6~".to_vec(),
                    (KeyCode::KeyC, true) => b"\x03".to_vec(),
                    (KeyCode::KeyD, true) => b"\x04".to_vec(),
                    (KeyCode::KeyL, true) => b"\x0c".to_vec(),
                    (KeyCode::KeyZ, true) => b"\x1a".to_vec(),
                    (KeyCode::ArrowUp, _) => self.active_terminal_mut().cursor_key(b'A').to_vec(),
                    (KeyCode::ArrowDown, _) => self.active_terminal_mut().cursor_key(b'B').to_vec(),
                    (KeyCode::ArrowRight, _) => self.active_terminal_mut().cursor_key(b'C').to_vec(),
                    (KeyCode::ArrowLeft, _) => self.active_terminal_mut().cursor_key(b'D').to_vec(),
                    _ => return,
                };
                if self.modifiers.ctrl.is_active() || self.modifiers.alt.is_active() {
                    self.modifiers.ctrl = self.modifiers.ctrl.consume_one_shot();
                    self.modifiers.alt = self.modifiers.alt.consume_one_shot();
                    self.modifiers_changed = true;
                    SignalToUI::set_ui_signal();
                }
                let out = if alt && !bytes.starts_with(b"\x1b") {
                    let mut prefixed = Vec::with_capacity(bytes.len() + 1);
                    prefixed.push(0x1b);
                    prefixed.extend_from_slice(&bytes);
                    prefixed
                } else {
                    bytes
                };
                self.send_input(out);
            }
            _ => {}
        }
    }
}

impl TerminalView {
    pub fn focus_for_ime(&mut self, cx: &mut Cx, open_keyboard: bool) {
        let cell_h = cell_height_for(self.current_font_size());
        let gained_focus = !cx.has_key_focus(self.area);
        cx.set_key_focus(self.area);
        if open_keyboard {
            cx.show_text_ime_with_config(
                self.area,
                Rect {
                    pos: dvec2(PAD, PAD),
                    size: dvec2(0.0, cell_h),
                },
                TextInputConfig {
                    is_multiline: true,
                    soft_keyboard: SoftKeyboardConfig {
                        autocorrect: AutoCorrect::Disabled,
                        autocapitalize: AutoCapitalize::None,
                        ..Default::default()
                    },
                    ..Default::default()
                },
            );
            if gained_focus && cfg!(target_os = "android") {
                self.ime = ImeBuffer::default();
                self.sync_ime(cx);
            }
        }
    }

    pub fn current_font_size(&self) -> f64 {
        if self.font_size_pt >= MIN_FONT_SIZE {
            self.font_size_pt
        } else {
            DEFAULT_FONT_SIZE
        }
    }

    pub fn set_font_size(&mut self, cx: &mut Cx, size: f64) {
        let size = clamp_font_size(size);
        if (self.font_size_pt - size).abs() < 0.01 {
            return;
        }
        self.font_size_pt = size;
        self.text.text_style.font_size = size as f32;
        self.sent_geometries.clear();
        self.background.redraw(cx);
    }

    pub fn zoom_by(&mut self, cx: &mut Cx, delta: f64) {
        let cur = self.current_font_size();
        let step = if cur < 8.0 || (cur <= 8.0 && delta < 0.0) {
            delta * 0.5
        } else {
            delta
        };
        let next = clamp_font_size(cur + step);
        self.set_font_size_and_emit(cx, next);
    }

    fn set_font_size_and_emit(&mut self, cx: &mut Cx, size: f64) {
        let size = clamp_font_size(size);
        self.font_size_pt = size;
        self.text.text_style.font_size = size as f32;
        self.sent_geometries.clear();
        let rect = self.area.rect(cx);
        let cell_h = cell_height_for(size);
        let est_cell_w = size * 0.60;
        let cols = (((rect.size.x - 2.0 * PAD) / est_cell_w).floor() as u32).clamp(2, 400);
        let rows = (((rect.size.y - 2.0 * PAD) / cell_h).floor() as u32).clamp(1, 300);
        cx.widget_action(
            self.widget_uid(),
            TerminalViewAction::Zoom {
                font_size: size,
                cols,
                rows,
            },
        );
        self.background.redraw(cx);
    }

    fn link_at_point(&self, cx: &Cx, abs: Vec2d) -> Option<String> {
        let rect = self.area.rect(cx);
        let cell_h = cell_height_for(self.current_font_size());
        let cell_w = if self.last_cell_w > 0.0 {
            self.last_cell_w
        } else {
            self.current_font_size() * 0.60
        };
        let rel_x = abs.x - (rect.pos.x + PAD);
        let rel_y = abs.y - (rect.pos.y + PAD);
        if rel_x < 0.0 || rel_y < 0.0 {
            return None;
        }
        let col = (rel_x / cell_w).floor() as usize;
        let row = (rel_y / cell_h).floor() as usize;
        let (grid, wrapped) = self.visible_char_grid_and_wraps()?;
        if row >= grid.len() || col >= grid[0].len() {
            return None;
        }
        find_link_at_cell_with_wraps(&grid, &wrapped, row, col)
    }

    fn visible_char_grid_and_wraps(&self) -> Option<(Vec<Vec<char>>, Vec<bool>)> {
        let cols = self.geometry.cols as usize;
        let rows = self.geometry.rows as usize;
        if cols == 0 || rows == 0 {
            return None;
        }
        let active_id = self.shell_id();
        let term = self.terminals.get(active_id)?;
        let mut grid = vec![vec![' '; cols]; rows];
        let mut wrapped = vec![false; rows];
        for cell in term
            .visible_cells()
            .filter(|c| c.row < rows && c.col < cols)
        {
            if !cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                grid[cell.row][cell.col] = cell.ch;
            }
            if cell.col + 1 == cols && cell.flags.contains(Flags::WRAPLINE) {
                wrapped[cell.row] = true;
            }
        }
        Some((grid, wrapped))
    }

    /// Return the visible terminal contents as trimmed lines suitable for native
    /// Android text selection & copying.
    pub fn visible_text(&self) -> String {
        let Some((grid, _)) = self.visible_char_grid_and_wraps() else {
            return String::new();
        };
        let mut lines: Vec<String> = grid
            .into_iter()
            .map(|row| {
                let s: String = row.into_iter().collect();
                s.trim_end().to_owned()
            })
            .collect();
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let first_non_empty = lines.iter().position(|l| !l.is_empty()).unwrap_or(0);
        lines[first_non_empty..].join("\n")
    }

    /// Return the most recent URL visible on the active terminal screen.
    pub fn latest_link(&self) -> Option<String> {
        let (grid, wrapped) = self.visible_char_grid_and_wraps()?;
        extract_terminal_links(&grid, &wrapped)
            .into_iter()
            .last()
            .map(|l| l.url)
    }

    fn scroll_active(&mut self, cx: &mut Cx, lines: i32, abs: Vec2d) {
        let rect = self.area.rect(cx);
        let cell_h = cell_height_for(self.current_font_size());
        let cell_w = if self.last_cell_w > 0.0 {
            self.last_cell_w
        } else {
            self.current_font_size() * 0.60
        };
        let col = (((abs.x - (rect.pos.x + PAD)) / cell_w).floor() as i32 + 1)
            .clamp(1, self.geometry.cols.max(1) as i32) as usize;
        let row = (((abs.y - (rect.pos.y + PAD)) / cell_h).floor() as i32 + 1)
            .clamp(1, self.geometry.rows.max(1) as i32) as usize;
        if let Some(bytes) = self.active_terminal_mut().scroll_or_encode(lines, col, row) {
            self.send_input(bytes);
        } else {
            self.background.redraw(cx);
        }
    }

    pub fn shell_id(&self) -> &str {
        if self.active_shell_id.is_empty() {
            DEFAULT_SHELL_ID
        } else {
            &self.active_shell_id
        }
    }

    pub fn is_scrolled_up(&self) -> bool {
        let id = self.shell_id();
        self.terminals
            .get(id)
            .is_some_and(|t| t.display_offset() > 0)
    }

    pub fn scroll_to_bottom(&mut self, cx: &mut Cx) {
        self.active_terminal_mut().scroll_to_bottom();
        self.background.redraw(cx);
    }

    pub fn set_active_shell(&mut self, cx: &mut Cx, shell_id: &str) {
        let target = if shell_id.is_empty() {
            DEFAULT_SHELL_ID
        } else {
            shell_id
        };
        if self.active_shell_id == target && self.terminals.contains_key(&self.active_shell_id) {
            return;
        }
        self.active_shell_id = target.to_owned();
        let cols = self.geometry.cols.max(40) as usize;
        let rows = self.geometry.rows.max(20) as usize;
        let target_geom = self.geometry;
        self.terminals
            .entry(self.active_shell_id.clone())
            .or_insert_with(|| {
                let mut t = Terminal::default();
                t.resize(cols, rows);
                t
            });
        // Do not emit SIGWINCH if this shell was already sized to the current geometry.
        if target_geom.cols >= 10 && target_geom.rows >= 4 {
            self.send_geometry();
        }
        self.background.redraw(cx);
    }

    pub fn reset_shells(&mut self, cx: &mut Cx, geometry: Geometry) {
        self.terminals.clear();
        self.sent_geometries.clear();
        self.active_shell_id = DEFAULT_SHELL_ID.to_owned();
        let mut t = Terminal::default();
        t.resize(geometry.cols.max(40) as usize, geometry.rows.max(20) as usize);
        self.terminals.insert(self.active_shell_id.clone(), t);
        self.background.redraw(cx);
    }

    pub fn active_terminal_mut(&mut self) -> &mut Terminal {
        if self.active_shell_id.is_empty() {
            self.active_shell_id = DEFAULT_SHELL_ID.to_owned();
        }
        let cols = self.geometry.cols.max(40) as usize;
        let rows = self.geometry.rows.max(20) as usize;
        self.terminals
            .entry(self.active_shell_id.clone())
            .or_insert_with(|| {
                let mut t = Terminal::default();
                t.resize(cols, rows);
                t
            })
    }

    pub fn cursor_key(&mut self, code: u8) -> &'static [u8] {
        self.active_terminal_mut().cursor_key(code)
    }

    pub fn set_palette(&mut self, cx: &mut Cx, palette: Palette) {
        self.palette = Some(palette);
        self.background.redraw(cx);
    }

    fn palette(&self) -> Palette {
        self.palette
            .unwrap_or_else(|| resolve_palette(ThemeId::Pi, AppearanceMode::Dark, true))
    }

    fn apply_modifiers_if_single(&mut self, bytes: Vec<u8>) -> Vec<u8> {
        if (self.modifiers.ctrl.is_active() || self.modifiers.alt.is_active()) && bytes.len() == 1 {
            let out = self.modifiers.apply_to_ascii(bytes[0]);
            self.modifiers_changed = true;
            SignalToUI::set_ui_signal();
            out
        } else {
            bytes
        }
    }

    pub fn send_text_submit(&mut self, text: &str) {
        let mut bytes = if text.len() <= 2 && !text.contains('\n') {
            text.as_bytes().to_vec()
        } else {
            self.active_terminal_mut().prepare_paste(text)
        };
        bytes.push(b'\r');
        self.send_input(bytes);
    }

    fn sync_ime(&self, cx: &mut Cx) {
        let text = self.ime.state();
        let caret = CharOffset::from_utf16_index(text, text.encode_utf16().count());
        cx.sync_ime_state(text.into(), caret..caret, None);
    }

    pub fn send_geometry(&mut self) {
        if self.geometry.cols < 10 || self.geometry.rows < 4 {
            return;
        }
        let shell = self.shell_id().to_owned();
        let prev = self.sent_geometries.get(&shell).copied();
        let unchanged = prev
            .is_some_and(|p| p.cols == self.geometry.cols && p.rows == self.geometry.rows);
        if unchanged {
            if self
                .pending_resize
                .as_ref()
                .is_some_and(|(s, _, _)| s == &shell)
            {
                self.pending_resize = None;
            }
            return;
        }
        // First geometry for a newly opened shell is sent immediately; subsequent
        // resizes are debounced 160ms so keyboard animations, status strips, and
        // screen switches do not spam SIGWINCH and flash full-screen TUIs like agy.
        let send_now = if prev.is_none() {
            true
        } else {
            let now = std::time::Instant::now();
            match &self.pending_resize {
                Some((s, g, since))
                    if s == &shell
                        && g.cols == self.geometry.cols
                        && g.rows == self.geometry.rows =>
                {
                    now.duration_since(*since) >= std::time::Duration::from_millis(160)
                }
                _ => {
                    self.pending_resize = Some((shell.clone(), self.geometry, now));
                    false
                }
            }
        };
        if send_now
            && self
                .session
                .as_ref()
                .is_some_and(|s| s.resize_for(&shell, self.geometry))
        {
            self.sent_geometries.insert(shell, self.geometry);
            self.pending_resize = None;
        }
    }

    pub fn reset_ime_buffer(&mut self, cx: &mut Cx) {
        self.ime = ImeBuffer::default();
        self.sync_ime(cx);
    }

    pub fn send_input(&mut self, data: Vec<u8>) {
        let shell = self.shell_id().to_owned();
        if !data.is_empty()
            && let Some(session) = &self.session
            && let Err(error) = session.input_for(&shell, data)
        {
            self.input_error = Some(error);
            SignalToUI::set_ui_signal();
        }
    }

    pub fn consume_output(&mut self, cx: &mut Cx) {
        self.send_geometry();
        self.more_output = false;
        let ready = self
            .session
            .as_ref()
            .is_some_and(|s| s.status() != Status::Connecting);
        if !ready {
            return;
        }
        // Process up to 512 KiB per UI tick so large TUI repaints (like agy's
        // full-screen clear+redraw frames) land atomically without flashing black.
        let mut budget: usize = 512 * 1024;
        let mut redraw = false;
        let mut pending_replies: Vec<(String, Vec<u8>)> = Vec::new();
        let cols = self.geometry.cols.max(40) as usize;
        let rows = self.geometry.rows.max(20) as usize;
        let active_shell = self.shell_id().to_owned();

        while budget > 0 {
            let next = self
                .session
                .as_ref()
                .and_then(Session::try_terminal_chunk);
            let Some(chunk) = next else {
                break;
            };
            let tid = chunk.terminal_id;
            budget = budget.saturating_sub(chunk.bytes.len().max(1));
            let term = if chunk.full && !chunk.bytes.is_empty() {
                let mut t = Terminal::default();
                t.resize(cols, rows);
                self.terminals.insert(tid.clone(), t);
                self.terminals.get_mut(&tid).unwrap()
            } else {
                self.terminals.entry(tid.clone()).or_insert_with(|| {
                    let mut t = Terminal::default();
                    t.resize(cols, rows);
                    t
                })
            };
            if !chunk.bytes.is_empty() {
                term.feed(&chunk.bytes);
            }
            let replies = term.take_replies();
            if !replies.is_empty() {
                pending_replies.push((tid.clone(), replies));
            }
            if tid == active_shell {
                redraw = true;
            }
        }
        if budget == 0 {
            self.more_output = true;
            SignalToUI::set_ui_signal();
        }
        for (tid, replies) in pending_replies {
            if let Some(session) = &self.session {
                let _ = session.input_for(&tid, replies);
            }
        }
        // Avoid painting a half-finished frame (e.g. right after `\x1b[2J` clear)
        // when more bytes from the same burst are already queued.
        if redraw && !self.more_output {
            self.background.redraw(cx);
        }
    }
}

fn color(color: Color, pal: Palette) -> Vec4f {
    let is_dark = pal.is_dark();
    let rgb = match color {
        Color::Spec(rgb) => [rgb.r, rgb.g, rgb.b],
        Color::Named(NamedColor::Background) => return pal.term_bg,
        Color::Named(NamedColor::Foreground) => return pal.text,
        Color::Named(name) if (name as usize) < 16 => return indexed(name as u8, is_dark),
        Color::Named(_) => return pal.text,
        Color::Indexed(index) => return indexed(index, is_dark),
    };
    to_vec(rgb)
}

fn indexed(index: u8, is_dark: bool) -> Vec4f {
    const BASIC_DARK: [[u8; 3]; 16] = [
        [24, 24, 28],
        [239, 68, 68],
        [52, 211, 153],
        [245, 158, 11],
        [56, 189, 248],
        [192, 132, 252],
        [34, 211, 238],
        [229, 229, 229],
        [123, 128, 137],
        [248, 113, 113],
        [74, 222, 128],
        [251, 191, 36],
        [96, 165, 250],
        [216, 180, 254],
        [103, 232, 249],
        [255, 255, 255],
    ];
    const BASIC_LIGHT: [[u8; 3]; 16] = [
        [40, 40, 40],
        [190, 24, 24],
        [21, 128, 61],
        [161, 98, 7],
        [29, 78, 216],
        [126, 34, 206],
        [14, 116, 144],
        [82, 82, 91],
        [113, 113, 122],
        [220, 38, 38],
        [22, 163, 74],
        [180, 83, 9],
        [37, 99, 235],
        [147, 51, 234],
        [8, 145, 178],
        [24, 24, 27],
    ];
    let basic = if is_dark { &BASIC_DARK } else { &BASIC_LIGHT };
    to_vec(match index {
        0..=15 => basic[index as usize],
        16..=231 => {
            let n = index - 16;
            let level = |i: u8| if i == 0 { 0 } else { 55 + i * 40 };
            [level(n / 36), level((n / 6) % 6), level(n % 6)]
        }
        _ => [8 + (index - 232) * 10; 3],
    })
}

fn to_vec([r, g, b]: [u8; 3]) -> Vec4f {
    vec4(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        1.0,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TerminalLink {
    url: String,
    start_row: usize,
    start_col: usize,
    end_row: usize,
    end_col: usize,
}

impl TerminalLink {
    fn row_spans(&self, cols: usize) -> Vec<(usize, usize, usize)> {
        if cols == 0 {
            return Vec::new();
        }
        let mut spans = Vec::new();
        for r in self.start_row..=self.end_row {
            let c0 = if r == self.start_row { self.start_col } else { 0 };
            let c1 = if r == self.end_row {
                self.end_col.min(cols - 1)
            } else {
                cols - 1
            };
            if c0 <= c1 {
                spans.push((r, c0, c1));
            }
        }
        spans
    }

    fn contains_with_tolerance(&self, row: usize, col: usize, cols: usize) -> bool {
        for (r, c0, c1) in self.row_spans(cols) {
            if r == row && col >= c0.saturating_sub(1) && col <= c1.saturating_add(1) {
                return true;
            }
        }
        false
    }
}

fn is_url_char(ch: char) -> bool {
    !ch.is_whitespace()
        && !ch.is_control()
        && !matches!(ch, '<' | '>' | '"' | '\'' | '`' | '\u{00a0}')
}

fn trim_trailing_url_punct(chars: &mut Vec<(usize, usize, char)>) {
    while let Some(&(_, _, last)) = chars.last() {
        let should_strip = match last {
            '.' | ',' | ';' | ':' | '!' | '?' => true,
            ')' => {
                let opens = chars.iter().filter(|&&(_, _, c)| c == '(').count();
                let closes = chars.iter().filter(|&&(_, _, c)| c == ')').count();
                closes > opens
            }
            ']' => {
                let opens = chars.iter().filter(|&&(_, _, c)| c == '[').count();
                let closes = chars.iter().filter(|&&(_, _, c)| c == ']').count();
                closes > opens
            }
            '}' => {
                let opens = chars.iter().filter(|&&(_, _, c)| c == '{').count();
                let closes = chars.iter().filter(|&&(_, _, c)| c == '}').count();
                closes > opens
            }
            _ => false,
        };
        if should_strip {
            chars.pop();
        } else {
            break;
        }
    }
}

fn extract_terminal_links(grid: &[Vec<char>], wrapped_rows: &[bool]) -> Vec<TerminalLink> {
    let rows = grid.len();
    let cols = grid.first().map_or(0, Vec::len);
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let mut links = Vec::new();
    let mut r = 0usize;
    let mut c = 0usize;
    while r < rows {
        let row_slice = &grid[r];
        let rem_len = cols.saturating_sub(c);
        let starts_http = rem_len >= 8
            && row_slice[c..c + 7] == ['h', 't', 't', 'p', ':', '/', '/'];
        let starts_https = rem_len >= 9
            && row_slice[c..c + 8] == ['h', 't', 't', 'p', 's', ':', '/', '/'];
        if starts_http || starts_https {
            let scheme_len = if starts_https { 8 } else { 7 };
            let mut collected: Vec<(usize, usize, char)> = Vec::new();
            let mut cr = r;
            let mut cc = c;
            while cr < rows {
                let ch = grid[cr][cc];
                let row_wrapped = wrapped_rows.get(cr).copied().unwrap_or(false);
                if !is_url_char(ch) {
                    // Handle TUIs that soft-wrap a URL before the right edge
                    // (leaving trailing margin spaces before `cols`).
                    let rest_blank = grid[cr][cc..].iter().all(|&x| x == ' ');
                    let trailing = cols.saturating_sub(cc);
                    let next_ch = if cr + 1 < rows { grid[cr + 1][0] } else { ' ' };
                    let last_url_ch = collected.last().map(|&(_, _, c)| c);
                    let ends_with_joiner = matches!(
                        last_url_ch,
                        Some('-' | '/' | '_' | '?' | '&' | '=' | '#' | '%' | '+' | ':' | '~')
                    );
                    let looks_like_continuation = next_ch.is_ascii_lowercase()
                        || next_ch.is_ascii_digit()
                        || matches!(
                            next_ch,
                            '/' | '-'
                                | '_'
                                | '.'
                                | '?'
                                | '&'
                                | '='
                                | '#'
                                | '%'
                                | '+'
                                | ':'
                                | '~'
                        );
                    let near_right_edge = row_wrapped
                        || trailing <= 3
                        || (trailing <= 8 && looks_like_continuation)
                        || (trailing <= 24 && ends_with_joiner && looks_like_continuation);
                    if rest_blank
                        && near_right_edge
                        && cr + 1 < rows
                        && is_url_char(next_ch)
                    {
                        cr += 1;
                        cc = 0;
                        continue;
                    }
                    break;
                }
                collected.push((cr, cc, ch));
                if cc + 1 < cols {
                    cc += 1;
                } else {
                    // Continue onto the next row if alacritty marked this row WRAPLINE
                    // or if the URL reached the right edge and row+1 starts with URL chars.
                    if cr + 1 < rows && (row_wrapped || is_url_char(grid[cr + 1][0])) {
                        cr += 1;
                        cc = 0;
                    } else {
                        break;
                    }
                }
            }
            trim_trailing_url_punct(&mut collected);
            if collected.len() > scheme_len {
                let url: String = collected.iter().map(|&(_, _, ch)| ch).collect();
                let (sr, sc, _) = collected[0];
                let (er, ec, _) = *collected.last().unwrap();
                links.push(TerminalLink {
                    url,
                    start_row: sr,
                    start_col: sc,
                    end_row: er,
                    end_col: ec,
                });
                r = er;
                c = ec + 1;
                if c >= cols {
                    r += 1;
                    c = 0;
                }
                continue;
            }
        }
        c += 1;
        if c >= cols {
            r += 1;
            c = 0;
        }
    }
    links
}

fn find_link_at_cell_with_wraps(
    grid: &[Vec<char>],
    wrapped_rows: &[bool],
    row: usize,
    col: usize,
) -> Option<String> {
    let cols = grid.first().map_or(0, Vec::len);
    extract_terminal_links(grid, wrapped_rows)
        .into_iter()
        .find(|link| link.contains_with_tolerance(row, col, cols))
        .map(|link| link.url)
}

#[cfg(test)]
pub fn find_link_at_cell(grid: &[Vec<char>], row: usize, col: usize) -> Option<String> {
    let wrapped = vec![false; grid.len()];
    find_link_at_cell_with_wraps(grid, &wrapped, row, col)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinch_zoom_scales_diagonally_both_columns_and_rows() {
        assert!((scale_pinch_font_size(10.0, 100.0, 150.0) - 15.0).abs() < 1e-6);
        assert_eq!(scale_pinch_font_size(10.0, 100.0, 400.0), MAX_FONT_SIZE);
        assert_eq!(scale_pinch_font_size(10.0, 100.0, 10.0), MIN_FONT_SIZE);
        // Cell height must scale strictly proportionally down to MIN_FONT_SIZE (no 11px floor)
        let h_small = cell_height_for(3.5);
        let h_mid = cell_height_for(7.0);
        let h_large = cell_height_for(14.0);
        assert!((h_mid / h_small - 2.0).abs() < 1e-6);
        assert!((h_large / h_mid - 2.0).abs() < 1e-6);
        // Viewport cols and rows should both double when halving font size
        let vp_w = 360.0 - 2.0 * PAD;
        let vp_h = 640.0 - 2.0 * PAD;
        let cols_14 = (vp_w / (14.0 * 0.60)).floor();
        let rows_14 = (vp_h / cell_height_for(14.0)).floor();
        let cols_7 = (vp_w / (7.0 * 0.60)).floor();
        let rows_7 = (vp_h / cell_height_for(7.0)).floor();
        let cols_35 = (vp_w / (3.5 * 0.60)).floor();
        let rows_35 = (vp_h / cell_height_for(3.5)).floor();
        assert!((cols_7 / cols_14 - 2.0).abs() < 0.05);
        assert!((rows_7 / rows_14 - 2.0).abs() < 0.05);
        assert!((cols_35 / cols_7 - 2.0).abs() < 0.05);
        assert!((rows_35 / rows_7 - 2.0).abs() < 0.05);
    }

    #[test]
    fn detects_single_line_and_wrapped_terminal_links() {
        let make_grid = |lines: &[&str], width: usize| -> Vec<Vec<char>> {
            lines
                .iter()
                .map(|line| {
                    let mut v: Vec<char> = line.chars().collect();
                    v.resize(width, ' ');
                    v
                })
                .collect()
        };
        let g = make_grid(
            &[
                "Download: http://100.92.23.94:8766/collie.apk.",
                "Local: (http://localhost:3000/app?x=1) ok",
            ],
            50,
        );
        assert_eq!(
            find_link_at_cell(&g, 0, 20).as_deref(),
            Some("http://100.92.23.94:8766/collie.apk")
        );
        assert_eq!(
            find_link_at_cell(&g, 1, 16).as_deref(),
            Some("http://localhost:3000/app?x=1")
        );
        assert_eq!(find_link_at_cell(&g, 0, 2), None);

        // Wrapped URL spanning two narrow lines
        let wrapped = make_grid(
            &["Link: https://example.com/very", "/long/path/page.html done"],
            30,
        );
        assert_eq!(
            find_link_at_cell(&wrapped, 0, 12).as_deref(),
            Some("https://example.com/very/long/path/page.html")
        );
        assert_eq!(
            find_link_at_cell(&wrapped, 1, 5).as_deref(),
            Some("https://example.com/very/long/path/page.html")
        );

        // Soft-wrapped URL ending 1–8 columns before the right edge (e.g. TUI right margin)
        let soft_wrapped = make_grid(
            &["https://github.com/johtok/collie/releases/tag/v0.1.0-alpha.4", "1"],
            66,
        );
        assert_eq!(
            find_link_at_cell(&soft_wrapped, 0, 10).as_deref(),
            Some("https://github.com/johtok/collie/releases/tag/v0.1.0-alpha.41")
        );
        assert_eq!(
            find_link_at_cell(&soft_wrapped, 1, 0).as_deref(),
            Some("https://github.com/johtok/collie/releases/tag/v0.1.0-alpha.41")
        );
    }
}
