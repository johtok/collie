//! High-volume deterministic fuzz / property stress tests for Collie's core
//! profile parser, upload path sanitizer, store loader, and terminal emulator.

use collie_core::{
    build_upload_path, profile::Profile, sanitize_upload_ext, store::CollieStore,
};
use collie_terminal::Terminal;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn gen_bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = (self.next() as usize) % (max_len + 1);
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            let pick = self.next() % 10;
            let b = match pick {
                0 => b'\x1b',
                1 => b'[',
                2 => b']',
                3 => b'{',
                4 => b'}',
                5 => b'\'',
                6 => b'"',
                7 => b'\n',
                8 => (self.next() % 128) as u8,
                _ => (self.next() % 256) as u8,
            };
            out.push(b);
        }
        out
    }

    fn gen_str(&mut self, max_len: usize) -> String {
        let bytes = self.gen_bytes(max_len);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[test]
fn fuzz_profile_and_upload_sanitizer_never_panic() {
    let mut rng = Rng(0xC011_1E5E_ED12_3456);
    for _ in 0..10_000 {
        let s = rng.gen_str(96);
        let ext = sanitize_upload_ext(&s);
        assert!(ext.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
        assert!(!ext.is_empty() && ext.len() <= 5);
        let path = build_upload_path(&s);
        assert!(path.starts_with("/tmp/collie-upload-"));
        assert!(!path.contains(".."));
        let _ = Profile::from_json(&s);
    }
}

#[test]
fn fuzz_terminal_feed_scroll_and_paste_never_panic() {
    let mut rng = Rng(0xDEAD_BEEF_CAFE_BABE);
    let mut term = Terminal::default();
    term.resize(80, 24);
    for _ in 0..5_000 {
        let bytes = rng.gen_bytes(64);
        term.feed(&bytes);
        let lines = ((rng.next() % 200) as i32) - 100;
        let col = (rng.next() % 200) as usize;
        let row = (rng.next() % 200) as usize;
        let _ = term.scroll_or_encode(lines, col, row);
        let _ = term.take_replies();
    }
}

#[test]
fn fuzz_store_rejects_oversized_and_corrupt_json() {
    let dir = std::env::temp_dir().join(format!(
        "collie-fuzz-store-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let path = CollieStore::file_path(&dir);
    let big = vec![b' '; 2 * 1024 * 1024 + 64];
    std::fs::write(&path, &big).unwrap();
    assert!(CollieStore::load_from_dir(&dir).is_err());

    let mut rng = Rng(0x1337_4242_9999_0001);
    for _ in 0..500 {
        let bytes = rng.gen_bytes(128);
        let _ = std::fs::write(&path, &bytes);
        let _ = CollieStore::load_from_dir(&dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
