//! Native, dependency-free NGINX access policy normalizer.
use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
type Span = (u8, u128, u128);

fn addr(s: &str) -> Result<(u8, u128), &'static str> {
    match s.parse::<IpAddr>().map_err(|_| "invalid IP address")? {
        IpAddr::V4(a) => Ok((32, u32::from(a) as u128)),
        IpAddr::V6(a) => {
            if a.to_ipv4_mapped().is_some() { return Err("use native IPv4, not IPv4-mapped IPv6"); }
            Ok((128, u128::from(a)))
        }
    }
}
fn maximum(bits: u8) -> u128 { if bits == 32 { u32::MAX as u128 } else { u128::MAX } }
fn mask(host: u8) -> u128 { if host == 128 { u128::MAX } else { (1u128 << host) - 1 } }
fn parse(s: &str) -> Result<Span, &'static str> {
    if let Some((a,b)) = s.split_once('-') {
        let (bits, lo) = addr(a)?; let (other, hi) = addr(b)?;
        if bits != other || lo > hi { return Err("reversed or mixed-family range"); }
        return Ok((bits, lo, hi));
    }
    if let Some((a,p)) = s.split_once('/') {
        let (bits, lo) = addr(a)?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) { return Err("invalid prefix"); }
        let prefix: u8 = p.parse().map_err(|_| "invalid prefix")?;
        if prefix > bits { return Err("invalid prefix"); }
        let m = mask(bits-prefix);
        if lo & m != 0 { return Err("subnet must use its network address"); }
        return Ok((bits, lo, lo | m));
    }
    let (bits, n) = addr(s)?; Ok((bits,n,n))
}
fn policy(input: &str, mode: &str) -> Result<String, &'static str> {
    if !matches!(mode, "http" | "https") { return Err("invalid mode"); }
    if input.trim() == "ANY" {
        return if mode == "https" { Ok("allow all;\n".into()) } else { Err("ANY forbidden for HTTP proxy") };
    }
    if input.len() > 16384 { return Err("access list too large"); }
    let mut spans = Vec::new();
    for token in input.split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';').filter(|s| !s.is_empty()) {
        if spans.len() >= 256 { return Err("too many entries"); }
        spans.push(parse(token)?);
    }
    if spans.is_empty() { return Err("empty access list"); }
    spans.sort_unstable();
    let mut merged: Vec<Span> = Vec::new();
    for (bits, lo, hi) in spans {
        if let Some(last) = merged.last_mut() {
            if last.0 == bits && lo <= last.2.saturating_add(1) {
                last.2 = last.2.max(hi); continue;
            }
        }
        merged.push((bits,lo,hi));
    }
    let mut output = String::new();
    let mut count = 0;
    for (bits, mut lo, hi) in merged {
        if lo == 0 && hi == maximum(bits) { return Err("unrestricted family; use explicit ANY only in HTTPS"); }
        loop {
            let mut host = (lo.trailing_zeros().min(bits as u32)) as u8;
            while lo | mask(host) > hi { host -= 1; }
            let end = lo | mask(host);
            let ip = if bits == 32 { Ipv4Addr::from(lo as u32).to_string() } else { Ipv6Addr::from(lo).to_string() };
            output.push_str(&format!("allow {}/{};\n", ip, bits-host));
            count += 1;
            if count > 4096 { return Err("expanded access list too large"); }
            if end == hi { break; }
            lo = end + 1;
        }
    }
    output.push_str("deny all;\n");
    Ok(output)
}
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let mut input = String::new();
    if io::stdin().take(16385).read_to_string(&mut input).is_err() {
        eprintln!("Invalid access-list input"); std::process::exit(2);
    }
    match policy(&input, &mode) {
        Ok(out) => print!("{out}"),
        Err(e) => { eprintln!("Invalid access list: {e}"); std::process::exit(2); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn exact_cover() {
        assert_eq!(policy("127.0.0.1-127.0.0.3, 10.10.0.0/24; fd00::5 fd00::10-fd00::1f","http").unwrap(),
            "allow 10.10.0.0/24;\nallow 127.0.0.1/32;\nallow 127.0.0.2/31;\nallow fd00::5/128;\nallow fd00::10/124;\ndeny all;\n");
        assert_eq!(policy("255.255.255.254-255.255.255.255","http").unwrap(),"allow 255.255.255.254/31;\ndeny all;\n");
        assert_eq!(policy("ffff:ffff:ffff:ffff:ffff:ffff:ffff:fffe-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff","https").unwrap(),"allow ffff:ffff:ffff:ffff:ffff:ffff:ffff:fffe/127;\ndeny all;\n");
    }
    #[test] fn reject_bad() {
        for s in ["", "ANY", "0.0.0.0/0", "::/0","0.0.0.0/1 128.0.0.0/1","0.0.0.0-255.255.255.255","192.0.2.9/24","192.0.2.4-192.0.2.2","192.0.2.1-::1","bad","192.0.2.1; allow all", "::ffff:192.0.2.1","1.2.3.4/33"] {
            assert!(policy(s,"http").is_err(),"{s}");
        }
        assert_eq!(policy("ANY","https").unwrap(),"allow all;\n");
    }
    #[test] fn merge_no_expansion() {
        assert_eq!(policy("192.0.2.1,192.0.2.2-192.0.2.3,192.0.2.2","http").unwrap(),
            "allow 192.0.2.1/32;\nallow 192.0.2.2/31;\ndeny all;\n");
    }
}
