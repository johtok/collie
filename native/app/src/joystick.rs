//! Compact press-and-pull 4-way cursor joystick widget for Collie's extra-keys dock.

use makepad_widgets::*;

use crate::theme::{AppearanceMode, Palette, ThemeId, resolve_palette};

pub const DEADZONE_PX: f64 = 9.0;
const MAX_PULL_PX: f64 = 24.0;
const MIN_REPEAT_SEC: f64 = 0.068;
const MAX_REPEAT_SEC: f64 = 0.175;

#[derive(Clone, Debug, Default)]
pub enum CursorJoystickAction {
    #[default]
    None,
    /// ANSI arrow suffix: `b'A'` up, `b'B'` down, `b'C'` right, `b'D'` left.
    Arrow(u8),
    End,
}

/// Map a drag offset `(dx, dy)` from press origin to an ANSI arrow code and repeat cadence.
pub fn joystick_vector(dx: f64, dy: f64) -> Option<(u8, f64)> {
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < DEADZONE_PX {
        return None;
    }
    let dir = if dx.abs() > dy.abs() {
        if dx > 0.0 { b'C' } else { b'D' }
    } else if dy > 0.0 {
        b'B'
    } else {
        b'A'
    };
    let strength = ((dist - DEADZONE_PX) / (MAX_PULL_PX - DEADZONE_PX)).clamp(0.0, 1.0);
    let interval = MAX_REPEAT_SEC - strength * (MAX_REPEAT_SEC - MIN_REPEAT_SEC);
    Some((dir, interval))
}

#[derive(Script, ScriptHook, Widget)]
pub struct CursorJoystick {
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
    #[rust]
    area: Area,
    #[rust]
    active: bool,
    #[rust]
    origin: DVec2,
    #[rust]
    offset: DVec2,
    #[rust]
    current_dir: Option<u8>,
    #[rust]
    repeat_interval: f64,
    #[rust]
    repeat_timer: Timer,
    #[rust]
    palette: Option<Palette>,
}

impl CursorJoystick {
    pub fn set_palette(&mut self, cx: &mut Cx, palette: Palette) {
        self.palette = Some(palette);
        self.draw_quad.redraw(cx);
    }

    fn palette(&self) -> Palette {
        self.palette
            .unwrap_or_else(|| resolve_palette(ThemeId::Pi, AppearanceMode::Dark, true))
    }

    fn update_offset(&mut self, cx: &mut Cx, abs: DVec2) {
        let raw = abs - self.origin;
        let dist = (raw.x * raw.x + raw.y * raw.y).sqrt();
        let clamped = if dist > MAX_PULL_PX {
            raw * (MAX_PULL_PX / dist)
        } else {
            raw
        };
        self.offset = clamped;
        let next = joystick_vector(raw.x, raw.y);
        match next {
            Some((dir, interval)) => {
                self.repeat_interval = interval;
                if self.current_dir != Some(dir) {
                    self.current_dir = Some(dir);
                    cx.widget_action(self.widget_uid(), CursorJoystickAction::Arrow(dir));
                    self.repeat_timer = cx.start_timeout(interval);
                }
            }
            None => {
                self.current_dir = None;
                cx.stop_timer(self.repeat_timer);
            }
        }
        self.draw_quad.redraw(cx);
    }

    fn release(&mut self, cx: &mut Cx) {
        let was_active = self.active;
        self.active = false;
        self.offset = DVec2::default();
        self.current_dir = None;
        cx.stop_timer(self.repeat_timer);
        if was_active {
            self.draw_quad.redraw(cx);
            cx.widget_action(self.widget_uid(), CursorJoystickAction::End);
        }
    }
}

impl Widget for CursorJoystick {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        if self.repeat_timer.is_event(event).is_some() {
            if self.active
                && let Some(dir) = self.current_dir
            {
                cx.widget_action(self.widget_uid(), CursorJoystickAction::Arrow(dir));
                self.repeat_timer = cx.start_timeout(self.repeat_interval);
            }
            return;
        }
        match event.hits(cx, self.area) {
            Hit::FingerDown(e) => {
                self.active = true;
                self.origin = e.abs;
                self.offset = DVec2::default();
                self.current_dir = None;
                self.repeat_interval = MAX_REPEAT_SEC;
                self.draw_quad.redraw(cx);
            }
            Hit::FingerMove(e) if self.active => {
                self.update_offset(cx, e.abs);
            }
            Hit::FingerUp(_) => {
                self.release(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let p = self.palette();
        let rect = cx.walk_turtle(walk);
        cx.add_aligned_rect_area(&mut self.area, rect);

        // Outer hairline button shell
        self.draw_quad.color = if self.active { p.surface2 } else { p.surface };
        self.draw_quad.draw_abs(cx, rect);
        let b = 1.0;
        self.draw_quad.color = if self.active { p.text } else { p.border };
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: rect.pos,
                size: dvec2(rect.size.x, b),
            },
        );
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: dvec2(rect.pos.x, rect.pos.y + rect.size.y - b),
                size: dvec2(rect.size.x, b),
            },
        );
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: rect.pos,
                size: dvec2(b, rect.size.y),
            },
        );
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: dvec2(rect.pos.x + rect.size.x - b, rect.pos.y),
                size: dvec2(b, rect.size.y),
            },
        );

        let center = rect.pos + rect.size * 0.5;

        // Subtle 4-way directional ticks (crosshair dots)
        let tick_r = 2.0;
        let tick_dx = (rect.size.x * 0.30).min(16.0);
        let tick_dy = (rect.size.y * 0.30).min(9.0);
        for (dir, pos) in [
            (b'A', dvec2(center.x, center.y - tick_dy)),
            (b'B', dvec2(center.x, center.y + tick_dy)),
            (b'D', dvec2(center.x - tick_dx, center.y)),
            (b'C', dvec2(center.x + tick_dx, center.y)),
        ] {
            self.draw_quad.color = if self.current_dir == Some(dir) {
                p.text
            } else {
                p.border_hi
            };
            self.draw_quad.draw_abs(
                cx,
                Rect {
                    pos: dvec2(pos.x - tick_r * 0.5, pos.y - tick_r * 0.5),
                    size: dvec2(tick_r, tick_r),
                },
            );
        }

        // Sliding thumb nub (scaled visually to stay inside button bounds)
        let vis_x = (self.offset.x / MAX_PULL_PX) * (rect.size.x * 0.24).min(10.0);
        let vis_y = (self.offset.y / MAX_PULL_PX) * (rect.size.y * 0.24).min(6.0);
        let knob = if self.active { 8.0 } else { 7.0 };
        self.draw_quad.color = if self.active { p.text } else { p.muted };
        self.draw_quad.draw_abs(
            cx,
            Rect {
                pos: dvec2(center.x + vis_x - knob * 0.5, center.y + vis_y - knob * 0.5),
                size: dvec2(knob, knob),
            },
        );

        DrawStep::done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_pull_offset_to_direction_and_speed() {
        assert_eq!(joystick_vector(0.0, 0.0), None);
        assert_eq!(joystick_vector(5.0, -4.0), None);
        assert_eq!(joystick_vector(0.0, -14.0).map(|v| v.0), Some(b'A'));
        assert_eq!(joystick_vector(0.0, 14.0).map(|v| v.0), Some(b'B'));
        assert_eq!(joystick_vector(14.0, 0.0).map(|v| v.0), Some(b'C'));
        assert_eq!(joystick_vector(-14.0, 0.0).map(|v| v.0), Some(b'D'));
        let (_, slow) = joystick_vector(10.0, 0.0).unwrap();
        let (_, fast) = joystick_vector(30.0, 0.0).unwrap();
        assert!(fast < slow);
    }
}
