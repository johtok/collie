// Android Makepad emits full editable snapshots, not only committed deltas.
// A sentinel gives the soft keyboard one deletable character at an empty prompt.
const SENTINEL: &str = "\u{200b}";
const MAX_EDITABLE_BYTES: usize = 16 * 1024;

pub struct ImeBuffer {
    committed: String,
}

impl Default for ImeBuffer {
    fn default() -> Self {
        Self {
            committed: SENTINEL.into(),
        }
    }
}

pub struct ImeEdit {
    pub bytes: Vec<u8>,
    pub rebase: bool,
}

impl ImeBuffer {
    pub fn state(&self) -> &str {
        &self.committed
    }

    pub fn update(&mut self, snapshot: &str, composing: bool) -> Result<ImeEdit, &'static str> {
        let none = ImeEdit {
            bytes: Vec::new(),
            rebase: false,
        };
        if composing || snapshot == self.committed {
            return Ok(none);
        }
        if snapshot.len() > MAX_EDITABLE_BYTES {
            return Err("The keyboard buffer is too large; send a smaller edit.");
        }
        let shared: usize = self
            .committed
            .chars()
            .zip(snapshot.chars())
            .take_while(|(old, new)| old == new)
            .map(|(ch, _)| ch.len_utf8())
            .sum();
        let removed = &self.committed[shared..];
        if removed.contains(['\n', '\r']) {
            return Err("The keyboard cannot edit text from a previous terminal line.");
        }
        let mut bytes = vec![0x7f; removed.chars().count()];
        let mut saw_newline = false;
        for c in snapshot[shared..].chars() {
            match c {
                '\n' | '\r' => {
                    bytes.push(b'\r');
                    saw_newline = true;
                }
                '\t' => bytes.push(b'\t'),
                c if c.is_control() => {}
                c => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            }
        }
        // Always rebase back to the sentinel when empty or after pressing Enter so
        // pressing Up / recalling history / backspacing on a new prompt always works.
        let rebase = snapshot.is_empty() || saw_newline;
        self.committed.clear();
        self.committed.push_str(snapshot);
        Ok(ImeEdit { bytes, rebase })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_state_commits_once_without_forwarding_preedit() {
        let mut ime = ImeBuffer::default();
        assert!(ime.update("\u{200b}h", true).unwrap().bytes.is_empty());
        assert!(ime.update("\u{200b}ㅎ", true).unwrap().bytes.is_empty());
        assert_eq!(
            ime.update("\u{200b}한", false).unwrap().bytes,
            "한".as_bytes()
        );
        assert!(ime.update("\u{200b}한", false).unwrap().bytes.is_empty());
        assert_eq!(
            ime.update("\u{200b}한🙂", false).unwrap().bytes,
            "🙂".as_bytes()
        );
        assert_eq!(ime.update("\u{200b}한", false).unwrap().bytes, b"\x7f");
        let edit = ime.update("\u{200b}한\n", false).unwrap();
        assert_eq!(edit.bytes, b"\r");
        assert!(edit.rebase);
        assert!(ime.update("\u{200b}다른 줄", false).is_err());
    }

    #[test]
    fn empty_buffer_supports_backspace() {
        let edit = ImeBuffer::default().update("", false).unwrap();
        assert_eq!(edit.bytes, b"\x7f");
        assert!(edit.rebase);
    }
}
