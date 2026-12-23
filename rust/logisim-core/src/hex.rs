//! Memory images: ROM contents embedded in projects and files for `--load`.

use crate::value::mask;

/// `v2.0 raw` data: hex words with optional decimal repeat counts (`4*ff`).
/// Malformed words are skipped, words past the end are ignored.
fn raw_words(text: &str, addr_bits: u32, width: u32) -> Vec<u64> {
    let size = 1usize << addr_bits;
    let mut out = vec![];
    let mut first = true;
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        if std::mem::take(&mut first) && line.starts_with('v') {
            continue;
        }
        for word in line.split_whitespace() {
            let (count, hex) = match word.split_once('*') {
                None => (Some(1), word),
                Some((n, h)) => (n.parse::<u64>().ok(), h),
            };
            if let (Some(n), Ok(v)) = (count, u64::from_str_radix(hex, 16)) {
                let n = n.min((size - out.len()) as u64) as usize;
                out.resize(out.len() + n, v & mask(width));
            }
        }
    }
    out
}

/// Parses the `contents` attribute of a ROM and fits it to its dimensions.
pub fn rom_contents(attr: &str, addr_bits: u32, width: u32) -> Option<Vec<u64>> {
    let (head, body) = attr.split_once('\n').unwrap_or((attr, ""));
    let mut t = head.split_whitespace();
    if t.next() != Some("addr/data:") {
        return None;
    }
    let a: u32 = t.next()?.parse().ok()?;
    let d: u32 = t.next()?.parse().ok()?;
    if a > 24 || !(1..=64).contains(&d) {
        return None;
    }
    let mut words = raw_words(body, a, d);
    words.truncate(1 << addr_bits);
    words.iter_mut().for_each(|w| *w &= mask(width));
    Some(words)
}

/// Decodes a memory image file: `v2.0 raw` or `v3.0 hex words
/// [plain|addressed]`. Returns the words from address 0 on.
pub fn image(text: &str, addr_bits: u32, width: u32) -> Result<Vec<u64>, String> {
    let header = text.lines().map(str::trim).find(|l| !l.is_empty()).ok_or("file contains no data")?;
    let tags: Vec<&str> = header.split_whitespace().collect();
    match tags[..] {
        ["v2.0", "raw"] => return Ok(raw_words(text, addr_bits, width)),
        ["v3.0", "hex", "words", ..] => {}
        _ => return Err(format!("unsupported memory image format '{header}' (use 'v2.0 raw' or 'v3.0 hex words')")),
    }
    let size = 1usize << addr_bits;
    let mut out: Vec<u64> = vec![];
    let mut at = 0usize;
    let hex = |w: &str| {
        let d = w.strip_prefix("0x").or_else(|| w.strip_prefix("0X")).unwrap_or(w);
        u64::from_str_radix(d, 16).map_err(|_| format!("'{w}' is not a hex number"))
    };
    let mut lines = text.lines().map(str::trim).skip_while(|l| l.is_empty());
    lines.next();
    for line in lines {
        let mut line = line.split('#').next().unwrap().trim();
        if let Some((addr, rest)) = line.split_once(':') {
            at = hex(addr.trim())? as usize;
            // What follows a double blank is the printable rendering.
            line = rest.trim_start().split("  ").next().unwrap();
        }
        for w in line.split_whitespace() {
            let v = hex(w)?;
            if at >= size {
                return Err(format!("more than {size} words"));
            }
            if at >= out.len() {
                out.resize(at + 1, 0);
            }
            out[at] = v & mask(width);
            at += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rom_run_lengths_and_junk() {
        let c = "addr/data: 3 8\n1 2*ff zz # comment\n 1a5 9*7";
        assert_eq!(rom_contents(c, 3, 8), Some(vec![1, 0xff, 0xff, 0xa5, 7, 7, 7, 7]));
        assert_eq!(rom_contents("nope", 3, 8), None);
    }
    #[test]
    fn images() {
        assert_eq!(image("v2.0 raw\n1 2 3", 4, 8), Ok(vec![1, 2, 3]));
        assert_eq!(image("v3.0 hex words addressed\n2: 0a 0b  ..", 4, 8), Ok(vec![0, 0, 10, 11]));
        assert!(image("v3.0 hex bytes\n00", 4, 8).is_err());
    }
}
