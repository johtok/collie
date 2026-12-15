pub use makepad_widgets;
use makepad_widgets::*;
use whip_native_terminal::{Color, Flags, NamedColor, Terminal};

mod ime;
mod ssh;
use ime::ImeBuffer;
use makepad_widgets::makepad_platform::ime::{
    AutoCapitalize, AutoCorrect, SoftKeyboardConfig, TextInputConfig,
};
use ssh::{Geometry, Session, Status};

app_main!(App);

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*
    use mod.draw.DrawColor
    use mod.draw.DrawText

    let TerminalView = #(TerminalView::register_widget(vm)){
        width: Fill height: Fill
        background: DrawColor{}
        text: DrawText{
            text_style: theme.font_code{font_size: 14.0}
        }
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.inner_size: vec2(430, 680)
                body +: {
                    keyboard_resize: true
                    View{
                        flow: Down width: Fill height: Fill
                        header := View{
                            flow: Right width: Fill height: Fit padding: 8 spacing: 8
                            status := Label{ width: Fill text: "Whip Native SSH" }
                            disconnect := Button{ text: "Disconnect" visible: false }
                        }
                        login := View{
                            flow: Down width: Fill height: Fit padding: 8 spacing: 6
                            host := TextInput{ width: Fill empty_text: "SSH hostname or IP" }
                            port := TextInput{ width: Fill empty_text: "Port (default 22)" }
                            user := TextInput{ width: Fill empty_text: "Username" }
                            password := TextInput{ width: Fill empty_text: "Password" is_password: true }
                            host_key := TextInput{ width: Fill empty_text: "Verified SSH server public key" }
                            connect := Button{ text: "Connect" }
                        }
                        terminal := TerminalView{}
                        keys := View{
                            visible: false flow: Right width: Fill height: Fit padding: 4 spacing: 4
                            send_esc := Button{ text: "Esc" }
                            send_tab := Button{ text: "Tab" }
                            send_interrupt := Button{ text: "Ctrl+C" }
                            send_up := Button{ text: "↑" }
                            send_down := Button{ text: "↓" }
                            send_left := Button{ text: "←" }
                            send_right := Button{ text: "→" }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Script, ScriptHook)]
struct App {
    #[live]
    ui: WidgetRef,
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        makepad_widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        if matches!(event, Event::Signal) {
            self.update_session(cx);
        }
    }
}

impl MatchEvent for App {
    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let terminal = self.ui.widget(cx, ids!(terminal));
        let Some(mut terminal) = terminal.borrow_mut::<TerminalView>() else {
            return;
        };
        let status = self.ui.label(cx, ids!(status));
        for (button, bytes) in [
            (ids!(send_esc), &b"\x1b"[..]),
            (ids!(send_tab), &b"\t"[..]),
            (ids!(send_interrupt), &b"\x03"[..]),
            (ids!(send_up), terminal.terminal.cursor_key(b'A')),
            (ids!(send_down), terminal.terminal.cursor_key(b'B')),
            (ids!(send_right), terminal.terminal.cursor_key(b'C')),
            (ids!(send_left), terminal.terminal.cursor_key(b'D')),
        ] {
            if self.ui.button(cx, button).clicked(actions) {
                terminal.send_input(bytes.to_vec());
            }
        }
        if self.ui.button(cx, ids!(disconnect)).clicked(actions) {
            terminal.session.take();
            cx.hide_text_ime();
            terminal.background.redraw(cx);
            self.ui.view(cx, ids!(keys)).set_visible(cx, false);
            self.ui.view(cx, ids!(login)).set_visible(cx, true);
            self.ui.button(cx, ids!(disconnect)).set_visible(cx, false);
            status.set_text(cx, "Disconnected");
        }
        if !self.ui.button(cx, ids!(connect)).clicked(actions) || terminal.session.is_some() {
            return;
        }
        let field = |id: &[LiveId]| self.ui.text_input(cx, id).text();
        let host = field(ids!(host));
        let port = field(ids!(port));
        let user = field(ids!(user));
        let host_key = field(ids!(host_key));
        let port = if port.trim().is_empty() {
            Some(22)
        } else {
            port.trim().parse::<u16>().ok().filter(|p| *p != 0)
        };
        let Some(port) = port else {
            status.set_text(cx, "Enter a valid SSH port.");
            return;
        };
        let password_field = self.ui.text_input(cx, ids!(password));
        let password = password_field.text();
        password_field.set_text(cx, "");
        match Session::start(
            host.trim(),
            port,
            user.trim(),
            &host_key,
            password,
            terminal.geometry,
        ) {
            Ok(session) => {
                let geometry = terminal.geometry;
                terminal.terminal = Terminal::default();
                terminal
                    .terminal
                    .resize(geometry.cols as usize, geometry.rows as usize);
                terminal.session = Some(session);
                terminal.sent_geometry = None;
                terminal.ime = ImeBuffer::default();
                status.set_text(cx, "Connecting…");
                cx.hide_text_ime();
                self.ui.view(cx, ids!(login)).set_visible(cx, false);
                self.ui.button(cx, ids!(disconnect)).set_visible(cx, true);
                terminal.background.redraw(cx);
            }
            Err(error) => status.set_text(cx, error),
        }
    }
}

impl App {
    fn update_session(&mut self, cx: &mut Cx) {
        let terminal = self.ui.widget(cx, ids!(terminal));
        let Some(mut terminal) = terminal.borrow_mut::<TerminalView>() else {
            return;
        };
        let Some(session) = terminal.session.as_ref() else {
            return;
        };
        let status = session.status();
        let label = self.ui.label(cx, ids!(status));
        match status {
            Status::Connecting => {}
            Status::Ready => {
                if !self.ui.view(cx, ids!(keys)).visible() {
                    self.ui.view(cx, ids!(keys)).set_visible(cx, true);
                }
                let message = terminal
                    .input_error
                    .take()
                    .unwrap_or("Connected · tap terminal to type");
                if label.text() != message {
                    label.set_text(cx, message);
                }
            }
            Status::Closed(reason) if !terminal.more_output => {
                terminal.session.take();
                cx.hide_text_ime();
                self.ui.view(cx, ids!(keys)).set_visible(cx, false);
                label.set_text(cx, reason);
                self.ui.view(cx, ids!(login)).set_visible(cx, true);
                self.ui.button(cx, ids!(disconnect)).set_visible(cx, false);
            }
            Status::Closed(_) => {}
        }
    }
}

const CELL_H: f64 = 20.0;
const PAD: f64 = 8.0;
const DEFAULT_BG: Vec4f = vec4(0.055, 0.075, 0.10, 1.0);
const DEFAULT_FG: Vec4f = vec4(0.86, 0.89, 0.93, 1.0);

#[derive(Script, ScriptHook, Widget)]
struct TerminalView {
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
    background: DrawColor,
    #[live]
    text: DrawText,
    #[rust]
    area: Area,
    #[rust]
    terminal: Terminal,
    #[rust]
    session: Option<Session>,
    #[rust]
    geometry: Geometry,
    #[rust]
    sent_geometry: Option<Geometry>,
    #[rust]
    drag_y: Option<f64>,
    #[rust]
    input_error: Option<&'static str>,
    #[rust]
    more_output: bool,
    #[rust]
    ime: ImeBuffer,
}

impl Widget for TerminalView {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        cx.begin_turtle(walk, self.layout);
        let rect = cx.turtle().rect();
        let cell_w = self
            .text
            .prepare_single_line_run(cx, "M")
            .and_then(|run| {
                run.glyphs
                    .first()
                    .map(|glyph| f64::from(glyph.advance_in_lpxs))
            })
            .filter(|width| *width > 0.0)
            .unwrap_or(f64::from(self.text.text_style.font_size) * 0.60);
        let cols = (((rect.size.x - 2.0 * PAD) / cell_w).floor() as usize).min(300);
        let rows = (((rect.size.y - 2.0 * PAD) / CELL_H).floor() as usize).min(150);
        if cols >= 2 && rows >= 1 {
            self.terminal.resize(cols, rows);
            let dpi = cx.current_dpi_factor();
            self.geometry = Geometry {
                cols: cols as u32,
                rows: rows as u32,
                cell_width: (cell_w * dpi).round() as u32,
                cell_height: (CELL_H * dpi).round() as u32,
            };
            self.send_geometry();
        }

        self.background.color = DEFAULT_BG;
        self.background.draw_abs(cx, rect);
        let origin = rect.pos + dvec2(PAD, PAD);
        let cells = self
            .terminal
            .visible_cells()
            .filter(|cell| cell.row < rows && cell.col < cols);
        for cell in cells {
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let pos = origin + dvec2(cell.col as f64 * cell_w, cell.row as f64 * CELL_H);
            let mut fg = color(cell.fg);
            let mut bg = color(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if bg != DEFAULT_BG {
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
                        size: dvec2(width, CELL_H),
                    },
                );
            }
            if !cell.flags.contains(Flags::HIDDEN) && (cell.ch != ' ' || !cell.combining.is_empty())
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
        if let Some((col, row)) = self
            .terminal
            .cursor()
            .filter(|(col, row)| *col < cols && *row < rows)
        {
            self.background.color = DEFAULT_FG;
            self.background.draw_abs(
                cx,
                Rect {
                    pos: origin + dvec2(col as f64 * cell_w, (row + 1) as f64 * CELL_H - 3.0),
                    size: dvec2(cell_w, 2.0),
                },
            );
        }
        cx.end_turtle_with_area(&mut self.area);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        if matches!(event, Event::Signal) {
            self.consume_output(cx);
        }
        match event.hits(cx, self.area) {
            Hit::FingerDown(e) => {
                self.drag_y = Some(e.abs.y);
            }
            Hit::FingerMove(e) => {
                if let Some(y) = &mut self.drag_y {
                    let lines = ((e.abs.y - *y) / CELL_H) as i32;
                    if lines != 0 {
                        *y += f64::from(lines) * CELL_H;
                        self.terminal.scroll(lines);
                        self.background.redraw(cx);
                    }
                }
            }
            Hit::FingerUp(e) => {
                self.drag_y = None;
                if self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.status() == Status::Ready)
                    && e.is_over
                    && (e.abs.y - e.abs_start.y).abs() < CELL_H
                {
                    let gained_focus = !cx.has_key_focus(self.area);
                    cx.set_key_focus(self.area);
                    cx.show_text_ime_with_config(
                        self.area,
                        Rect {
                            pos: dvec2(PAD, PAD),
                            size: dvec2(0.0, CELL_H),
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
            Hit::FingerScroll(e) => {
                let lines = (e.scroll.y / CELL_H).abs().ceil() as i32;
                self.terminal
                    .scroll(if e.scroll.y < 0.0 { lines } else { -lines });
                self.background.redraw(cx);
            }
            Hit::TextInput(e) if e.full_state_sync.is_some() => {
                let Some(state) = e.full_state_sync else {
                    return;
                };
                match self.ime.update(&state.text, state.composition.is_some()) {
                    Ok(edit) => {
                        self.send_input(edit.bytes);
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
                    self.terminal.prepare_paste(&e.input)
                } else {
                    e.input
                        .chars()
                        .filter(|c| !c.is_control())
                        .collect::<String>()
                        .into_bytes()
                };
                self.send_input(text);
            }
            Hit::KeyDown(e) => {
                let bytes: &[u8] = match (e.key_code, e.modifiers.control) {
                    (KeyCode::ReturnKey, _) => b"\r",
                    (KeyCode::Backspace, _) => b"\x7f",
                    (KeyCode::Escape, _) => b"\x1b",
                    (KeyCode::Tab, _) => b"\t",
                    (KeyCode::Delete, _) => b"\x1b[3~",
                    (KeyCode::KeyC, true) => b"\x03",
                    (KeyCode::KeyD, true) => b"\x04",
                    (KeyCode::KeyZ, true) => b"\x1a",
                    (KeyCode::ArrowUp, _) => self.terminal.cursor_key(b'A'),
                    (KeyCode::ArrowDown, _) => self.terminal.cursor_key(b'B'),
                    (KeyCode::ArrowRight, _) => self.terminal.cursor_key(b'C'),
                    (KeyCode::ArrowLeft, _) => self.terminal.cursor_key(b'D'),
                    _ => return,
                };
                self.send_input(bytes.to_vec());
            }
            _ => {}
        }
    }
}

impl TerminalView {
    fn sync_ime(&self, cx: &mut Cx) {
        let text = self.ime.state();
        let caret = CharOffset::from_utf16_index(text, text.encode_utf16().count());
        cx.sync_ime_state(text.into(), caret..caret, None);
    }

    fn send_geometry(&mut self) {
        if self.sent_geometry != Some(self.geometry)
            && self
                .session
                .as_ref()
                .is_some_and(|s| s.resize(self.geometry))
        {
            self.sent_geometry = Some(self.geometry);
        }
    }

    fn send_input(&mut self, data: Vec<u8>) {
        if !data.is_empty()
            && let Some(session) = &self.session
            && let Err(error) = session.input(data)
        {
            self.input_error = Some(error);
            SignalToUI::set_ui_signal();
        }
    }

    fn consume_output(&mut self, cx: &mut Cx) {
        self.send_geometry();
        self.more_output = false;
        let Some(session) = &self.session else { return };
        if session.status() == Status::Connecting {
            return;
        }
        let mut budget: usize = 64 * 1024;
        let mut redraw = false;
        while budget > 0 {
            let Some(chunk) = session.try_output() else {
                break;
            };
            budget = budget.saturating_sub(chunk.len());
            self.terminal.feed(&chunk);
            redraw = true;
        }
        if budget == 0 {
            self.more_output = true;
            SignalToUI::set_ui_signal();
        }
        if redraw {
            let replies = self.terminal.take_replies();
            self.send_input(replies);
            self.background.redraw(cx);
        }
    }
}

fn color(color: Color) -> Vec4f {
    let rgb = match color {
        Color::Spec(rgb) => [rgb.r, rgb.g, rgb.b],
        Color::Named(NamedColor::Background) => return DEFAULT_BG,
        Color::Named(NamedColor::Foreground) => return DEFAULT_FG,
        Color::Named(name) if (name as usize) < 16 => return indexed(name as u8),
        Color::Named(_) => return DEFAULT_FG,
        Color::Indexed(index) => return indexed(index),
    };
    to_vec(rgb)
}

fn indexed(index: u8) -> Vec4f {
    const BASIC: [[u8; 3]; 16] = [
        [0, 0, 0],
        [205, 0, 0],
        [0, 205, 0],
        [205, 205, 0],
        [52, 101, 224],
        [205, 0, 205],
        [0, 205, 205],
        [229, 229, 229],
        [127, 127, 127],
        [255, 0, 0],
        [0, 255, 0],
        [255, 255, 0],
        [92, 130, 255],
        [255, 0, 255],
        [0, 255, 255],
        [255, 255, 255],
    ];
    to_vec(match index {
        0..=15 => BASIC[index as usize],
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
