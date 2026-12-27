use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, Processor};

pub use alacritty_terminal::term::cell::Flags;
pub use alacritty_terminal::vte::ansi::{Color, NamedColor};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Size {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct Terminal {
    size: Size,
    term: Term<Replies>,
    parser: Processor,
    replies: Replies,
}

#[derive(Clone, Default)]
struct Replies(Arc<Mutex<Vec<u8>>>);

impl EventListener for Replies {
    fn send_event(&self, event: Event) {
        // Do not honor remote clipboard, window, or file requests.
        if let Event::PtyWrite(text) = event {
            self.0.lock().unwrap().extend_from_slice(text.as_bytes());
        }
    }
}

impl Default for Terminal {
    fn default() -> Self {
        let size = Size { cols: 40, rows: 20 };
        let config = Config {
            scrolling_history: 2_000,
            ..Config::default()
        };
        let replies = Replies::default();
        Self {
            size,
            term: Term::new(config, &size, replies.clone()),
            parser: Processor::new(),
            replies,
        }
    }
}

pub struct VisibleCell<'a> {
    pub col: usize,
    pub row: usize,
    pub ch: char,
    pub combining: &'a [char],
    pub flags: Flags,
    pub fg: Color,
    pub bg: Color,
}

impl Terminal {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let size = Size {
            cols: cols.clamp(2, 300),
            rows: rows.clamp(1, 150),
        };
        if size != self.size {
            self.term.resize(size);
            self.size = size;
        }
    }

    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut *self.replies.0.lock().unwrap())
    }

    pub fn cursor_key(&self, direction: u8) -> &'static [u8] {
        match (self.term.mode().contains(TermMode::APP_CURSOR), direction) {
            (true, b'A') => b"\x1bOA",
            (false, b'A') => b"\x1b[A",
            (true, b'B') => b"\x1bOB",
            (false, b'B') => b"\x1b[B",
            (true, b'C') => b"\x1bOC",
            (false, b'C') => b"\x1b[C",
            (true, b'D') => b"\x1bOD",
            (false, b'D') => b"\x1b[D",
            _ => b"",
        }
    }

    pub fn prepare_paste(&self, text: &str) -> Vec<u8> {
        let bracketed = self.term.mode().contains(TermMode::BRACKETED_PASTE);
        let mut bytes = Vec::new();
        if bracketed {
            bytes.extend_from_slice(b"\x1b[200~");
        }
        let text = text.replace("\r\n", "\n");
        for c in text.chars() {
            let c = match c {
                '\n' if !bracketed => '\r',
                '\r' | '\n' | '\t' => c,
                c if c.is_control() => continue,
                c => c,
            };
            bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
        if bracketed {
            bytes.extend_from_slice(b"\x1b[201~");
        }
        bytes
    }

    pub fn cursor(&self) -> Option<(usize, usize)> {
        let content = self.term.renderable_content();
        let cursor = content.cursor;
        let row = cursor.point.line.0 + content.display_offset as i32;
        (cursor.shape != CursorShape::Hidden && (0..self.size.rows as i32).contains(&row))
            .then_some((cursor.point.column.0, row as usize))
    }

    pub fn visible_cells(&self) -> impl Iterator<Item = VisibleCell<'_>> {
        let grid = self.term.grid();
        let offset = grid.display_offset() as i32;
        grid.display_iter().map(move |cell| VisibleCell {
            col: cell.point.column.0,
            row: (cell.point.line.0 + offset) as usize,
            ch: cell.c,
            combining: cell.zerowidth().unwrap_or_default(),
            flags: cell.flags,
            fg: cell.fg,
            bg: cell.bg,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_parser_state_across_byte_chunks() {
        let mut term = Terminal::default();
        term.feed(b"\x1b[38;2;10;20;");
        term.feed(b"30m\xe7\x95");
        term.feed(b"\x8c");
        let first = term.visible_cells().next().unwrap();
        assert_eq!(first.ch, '界');
        assert!(first.flags.contains(Flags::WIDE_CHAR));
        assert!(matches!(first.fg, Color::Spec(rgb) if (rgb.r, rgb.g, rgb.b) == (10, 20, 30)));
    }

    #[test]
    fn handles_replies_and_input_modes_without_trusting_clipboard_sequences() {
        let mut term = Terminal::default();
        term.feed(b"\x1b[2;4H\x1b[6n\x1b]52;c;?\x07");
        assert_eq!(term.take_replies(), b"\x1b[2;4R");
        assert!(term.take_replies().is_empty());
        assert_eq!(term.cursor_key(b'A'), b"\x1b[A");
        term.feed(b"\x1b[?1h\x1b[?2004h");
        assert_eq!(term.cursor_key(b'A'), b"\x1bOA");
        assert_eq!(
            term.prepare_paste("a\r\nb\x1b[201~"),
            b"\x1b[200~a\nb[201~\x1b[201~"
        );
    }

    #[test]
    fn cursor_tracks_ansi_visibility_and_position() {
        let mut term = Terminal::default();
        term.feed(b"\x1b[2;4H");
        assert_eq!(term.cursor(), Some((3, 1)));
        term.feed(b"\x1b[?25l");
        assert_eq!(term.cursor(), None);
    }

    #[test]
    fn scrollback_and_alternate_screen_survive_streaming() {
        let mut term = Terminal::default();
        term.resize(10, 2);
        term.feed(b"a\r\nb\r\nc");
        assert_eq!(term.visible_cells().next().unwrap().ch, 'b');
        term.scroll(1);
        assert_eq!(term.display_offset(), 1);
        assert_eq!(term.visible_cells().next().unwrap().ch, 'a');
        term.scroll_to_bottom();
        assert_eq!(term.display_offset(), 0);
        term.feed(b"\x1b[?1049h\x1b[Halt\x1b[?1049l");
        assert_eq!(term.visible_cells().next().unwrap().ch, 'b');
    }
}
