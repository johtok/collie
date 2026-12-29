//! High-volume deterministic fuzz / property stress tests for `collie-ssh`
//! Herdr JSON parsers and POSIX shell quoting.

use collie_ssh::herdr::{
    parse_core_ls_json, parse_legacy_snapshot_json, parse_run_address, shell_quote,
};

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

    fn gen_str(&mut self, max_len: usize) -> String {
        let len = (self.next() as usize) % (max_len + 1);
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            let b = match self.next() % 8 {
                0 => b'{',
                1 => b'}',
                2 => b'"',
                3 => b'\'',
                4 => b'\\',
                5 => b':',
                6 => (self.next() % 128) as u8,
                _ => (self.next() % 256) as u8,
            };
            bytes.push(b);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[test]
fn fuzz_herdr_parsers_and_shell_quote_never_panic() {
    let mut rng = Rng(0xA1B2_C3D4_E5F6_0718);
    for _ in 0..10_000 {
        let s = rng.gen_str(96);
        let name = rng.gen_str(24);
        let _ = parse_core_ls_json(&s, &name);
        let _ = parse_legacy_snapshot_json(&s, &name);
        if let Some(addr) = parse_run_address(&s) {
            assert!(!addr.is_empty());
            assert!(addr.len() <= 128);
            assert!(
                addr.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
            );
        }
        let q = shell_quote(&s);
        assert!(!q.is_empty());
    }
}
