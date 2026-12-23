//! Bilingual text (see `srs_core::lang`) and number formats.

pub use srs_core::lang::{is_en, set_english, tr, trs};

/// Format a count with thousands separators (Vietnamese uses '.').
/// Compact count for small badges: 999, 1,2k, 20k, 1,5M.
pub fn short(n: usize) -> String {
    let dec = if is_en() { '.' } else { ',' };
    let f = |v: f64, unit: &str| {
        if v < 10.0 {
            format!("{}{unit}", format!("{:.1}", v).replace('.', &dec.to_string()).trim_end_matches(&format!("{dec}0")[..]))
        } else {
            format!("{}{unit}", v.floor() as u64)
        }
    };
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => f(n as f64 / 1_000.0, "k"),
        _ => f(n as f64 / 1_000_000.0, "M"),
    }
}

pub fn num(n: usize) -> String {
    let s = n.to_string();
    let sep = if is_en() { ',' } else { '.' };
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

pub fn bytes(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        assert_eq!(num(1234567), "1.234.567");
        assert_eq!(num(12), "12");
        assert_eq!(bytes(2048), "2.0 KB");
        assert_eq!(short(999), "999");
        assert_eq!(short(1_000), "1k");
        assert_eq!(short(1_250), "1,2k");
        assert_eq!(short(20_011), "20k");
        assert_eq!(short(1_500_000), "1,5M");
    }
}

