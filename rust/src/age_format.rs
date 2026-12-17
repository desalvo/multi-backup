//! Bounded syntax for upstream age 1.4 hybrid native keys.
//! The age executable, not this parser, performs cryptographic key validation,
//! encryption and decryption. Keep legacy caller-specific policies unchanged.
const ALPHABET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const GENERATORS: [u32; 5] = [0x3b6a57b2,0x26508e6d,0x1ea119fa,0x3d4233dd,0x2a1462b3];
pub const HYBRID_RECIPIENT_LEN: usize = 1959;
const PUBLIC_HRP: &str = "age1pq";
const PRIVATE_HRP: &str = "AGE-SECRET-KEY-PQ-";

fn step(check: u32, value: u8) -> u32 {
    let top = check >> 25;
    let mut next = ((check & 0x1ffffff) << 5) ^ u32::from(value);
    for (i, generator) in GENERATORS.iter().enumerate() {
        if (top >> i) & 1 != 0 { next ^= *generator; }
    }
    next
}
fn encoded(s: &str, hrp: &str, bytes: usize, upper: bool) -> bool {
    let words = (bytes * 8 + 4) / 5;
    if s.len() != hrp.len() + 1 + words + 6 || !s.starts_with(hrp)
        || s.as_bytes()[hrp.len()] != b'1' { return false; }
    let mut check = 1u32;
    for c in hrp.bytes() { check = step(check, c.to_ascii_lowercase() >> 5); }
    check = step(check, 0);
    for c in hrp.bytes() { check = step(check, c.to_ascii_lowercase() & 31); }
    for (i, c) in s.as_bytes()[hrp.len()+1..].iter().copied().enumerate() {
        if (upper && c.is_ascii_lowercase()) || (!upper && c.is_ascii_uppercase()) {
            return false;
        }
        let Some(v) = ALPHABET.iter().position(|&a| a == c.to_ascii_lowercase()) else {
            return false;
        };
        let padding = words * 5 - bytes * 8;
        if i == words - 1 && v & ((1usize << padding) - 1) != 0 { return false; }
        check = step(check, v as u8);
    }
    check == 1
}
pub fn is_hybrid_recipient(s: &str) -> bool {
    // ML-KEM-768 public key (1184 bytes) plus X25519 public key (32 bytes).
    encoded(s, PUBLIC_HRP, 1216, false)
}
pub fn is_hybrid_identity(s: &str) -> bool {
    // Upstream hybrid identity serializes a 32-byte seed.
    encoded(s, PRIVATE_HRP, 32, true)
}
/// The PQ prefix never falls back to the classic validation path. The legacy
/// branch retains preexisting call-site semantics and a finite envelope limit.
pub fn recipient_with_legacy(s: &str, legacy_valid: bool) -> bool {
    if s.starts_with("age1pq1") { is_hybrid_recipient(s) }
    else { s.len() <= 256 && legacy_valid }
}
#[cfg(test)]
mod tests {
    use super::*;
    // Synthetic checksum-valid strings; not actual usable cryptographic keys.
    fn synthetic(hrp: &str, data: usize, upper: bool) -> String {
        let mut check = 1;
        for c in hrp.bytes() { check = step(check, c.to_ascii_lowercase() >> 5); }
        check = step(check, 0);
        for c in hrp.bytes() { check = step(check, c.to_ascii_lowercase() & 31); }
        for _ in 0..data+6 { check = step(check, 0); }
        let checksum = check ^ 1;
        let mut out = format!("{hrp}1{}", "q".repeat(data));
        for n in (0..6).rev() { out.push(ALPHABET[((checksum >> (5*n)) & 31) as usize] as char); }
        if upper { out.make_ascii_uppercase(); }
        out
    }
    #[test] fn exact_hybrid_public_and_private_envelopes() {
        let public = synthetic(PUBLIC_HRP, 1946, false);
        let private = synthetic(PRIVATE_HRP, 52, true);
        assert_eq!(public.len(), HYBRID_RECIPIENT_LEN);
        assert!(is_hybrid_recipient(&public));
        assert!(is_hybrid_identity(&private));
        assert!(recipient_with_legacy(&public, false));
        for malformed in [format!("{public}q"), public[..public.len()-1].to_owned(),
                          public.to_ascii_uppercase(), public.replacen("q", "!", 1)] {
            assert!(!recipient_with_legacy(&malformed, malformed.len() <= 256));
        }
        let mut bad = public.clone();
        let tail = bad.pop().unwrap();
        bad.push(if tail == 'q' { 'p' } else { 'q' });
        assert!(!recipient_with_legacy(&bad,true));
        assert!(!recipient_with_legacy("age1pq1short", true));
        assert!(!is_hybrid_identity(&private.to_ascii_lowercase()));
        assert!(recipient_with_legacy("age1fixture",true));
        assert!(!recipient_with_legacy(&"a".repeat(257),true));
    }
}
