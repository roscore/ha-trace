//! ISO-8601 parsing and calendar formatting without any date library.
//! All instants are milliseconds since the Unix epoch (UTC).

/// Days since 1970-01-01 for a proleptic Gregorian date.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of `days_from_civil`: (year, month, day).
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parse `YYYY-MM-DD[THH:MM[:SS[.fff]]][Z|±HH[:MM]]` (also with a space instead of `T`).
/// Missing offsets are read as UTC. Returns epoch milliseconds.
pub fn parse_iso(s: &str) -> Option<i64> {
    let s = s.trim();
    let b = s.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let num = |i: usize, n: usize| -> Option<i64> {
        let mut v = 0i64;
        for k in 0..n {
            let c = *b.get(i + k)?;
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (c - b'0') as i64;
        }
        Some(v)
    };
    let y = num(0, 4)?;
    if b.get(4) != Some(&b'-') {
        return None;
    }
    let mo = num(5, 2)?;
    if b.get(7) != Some(&b'-') {
        return None;
    }
    let d = num(8, 2)?;
    if !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) {
        return None;
    }
    let mut pos = 10usize;
    let (mut hh, mut mm, mut ss, mut ms, mut off_min) = (0i64, 0i64, 0i64, 0i64, 0i64);
    if pos < b.len() {
        match b[pos] {
            b'T' | b't' | b' ' => {}
            _ => return None,
        }
        pos += 1;
        hh = num(pos, 2)?;
        pos += 2;
        if b.get(pos) != Some(&b':') {
            return None;
        }
        mm = num(pos + 1, 2)?;
        pos += 3;
        if b.get(pos) == Some(&b':') {
            ss = num(pos + 1, 2)?;
            pos += 3;
            if matches!(b.get(pos), Some(b'.') | Some(b',')) {
                pos += 1;
                let start = pos;
                let mut frac = 0i64;
                let mut digits = 0;
                while let Some(&c) = b.get(pos) {
                    if c.is_ascii_digit() {
                        if digits < 3 {
                            frac = frac * 10 + (c - b'0') as i64;
                            digits += 1;
                        }
                        pos += 1;
                    } else {
                        break;
                    }
                }
                if pos == start {
                    return None;
                }
                while digits < 3 {
                    frac *= 10;
                    digits += 1;
                }
                ms = frac;
            }
        }
        if hh > 24 || mm > 59 || ss > 60 {
            return None;
        }
        match b.get(pos) {
            None => {}
            Some(b'Z') | Some(b'z') => pos += 1,
            Some(&c) if c == b'+' || c == b'-' => {
                let sign = if c == b'+' { 1 } else { -1 };
                pos += 1;
                let oh = num(pos, 2)?;
                pos += 2;
                let mut om = 0;
                if b.get(pos) == Some(&b':') {
                    om = num(pos + 1, 2)?;
                    pos += 3;
                } else if let Some(v) = num(pos, 2) {
                    om = v;
                    pos += 2;
                }
                if oh > 23 || om > 59 {
                    return None;
                }
                off_min = sign * (oh * 60 + om);
            }
            _ => return None,
        }
        if pos != b.len() {
            return None;
        }
    }
    let days = days_from_civil(y, mo, d);
    Some((days * 86_400 + hh * 3600 + mm * 60 + ss - off_min * 60) * 1000 + ms)
}

/// Epoch number from a JSON number: seconds (HA websocket) or milliseconds (JS).
pub fn from_epoch_number(f: f64) -> Option<i64> {
    if !f.is_finite() {
        return None;
    }
    let ms = if f.abs() >= 1.0e11 { f } else { f * 1000.0 };
    if ms.abs() > 8.0e15 {
        return None;
    }
    Some(ms.round() as i64)
}

/// Local calendar fields for an instant and a UTC offset in minutes.
/// Returns (year, month, day, hour, minute, second, millisecond).
pub fn split_local(ms: i64, off_min: i32) -> (i64, i64, i64, i64, i64, i64, i64) {
    let local = ms + off_min as i64 * 60_000;
    let days = local.div_euclid(86_400_000);
    let rem = local.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    (
        y,
        m,
        d,
        rem / 3_600_000,
        (rem / 60_000) % 60,
        (rem / 1000) % 60,
        rem % 1000,
    )
}

pub fn fmt_clock(ms: i64, off_min: i32, with_ms: bool) -> String {
    let (_, _, _, h, mi, s, f) = split_local(ms, off_min);
    if with_ms {
        format!("{:02}:{:02}:{:02}.{:03}", h, mi, s, f)
    } else {
        format!("{:02}:{:02}:{:02}", h, mi, s)
    }
}

pub fn fmt_hm(ms: i64, off_min: i32) -> String {
    let (_, _, _, h, mi, _, _) = split_local(ms, off_min);
    format!("{:02}:{:02}", h, mi)
}

pub fn fmt_date(ms: i64, off_min: i32) -> String {
    let (y, m, d, ..) = split_local(ms, off_min);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

pub fn fmt_md(ms: i64, off_min: i32) -> String {
    let (_, m, d, ..) = split_local(ms, off_min);
    format!("{:02}-{:02}", m, d)
}

pub fn fmt_datetime(ms: i64, off_min: i32) -> String {
    format!(
        "{} {}",
        fmt_date(ms, off_min),
        fmt_clock(ms, off_min, false)
    )
}

pub fn fmt_datetime_ms(ms: i64, off_min: i32) -> String {
    format!("{} {}", fmt_date(ms, off_min), fmt_clock(ms, off_min, true))
}

/// `UTC+09:00` style label.
pub fn fmt_offset(off_min: i32) -> String {
    let sign = if off_min < 0 { '-' } else { '+' };
    let a = off_min.abs();
    format!("UTC{}{:02}:{:02}", sign, a / 60, a % 60)
}

/// RFC 3339 in UTC with millisecond precision.
pub fn fmt_iso_utc(ms: i64) -> String {
    let (y, m, d, h, mi, s, f) = split_local(ms, 0);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y, m, d, h, mi, s, f
    )
}

/// RFC 3339 in UTC with microseconds, the shape Home Assistant writes (`+00:00`).
pub fn fmt_iso_ha(ms: i64) -> String {
    let (y, m, d, h, mi, s, f) = split_local(ms, 0);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}000+00:00",
        y, m, d, h, mi, s, f
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_offsets_and_fractions() {
        assert_eq!(
            parse_iso("2026-12-13T09:00:00+00:00"),
            Some(1_797_152_400_000)
        );
        assert_eq!(parse_iso("2026-12-13T09:00:00Z"), Some(1_797_152_400_000));
        assert_eq!(
            parse_iso("2026-12-13T18:00:00+09:00"),
            Some(1_797_152_400_000)
        );
        assert_eq!(parse_iso("2026-12-13 09:00:00"), Some(1_797_152_400_000));
        assert_eq!(
            parse_iso("2026-12-13T09:00:00.123456+00:00"),
            Some(1_797_152_400_123)
        );
        assert_eq!(parse_iso("2026-12-13T09:00:00.5Z"), Some(1_797_152_400_500));
        assert_eq!(parse_iso("2026-12-13"), Some(1_797_120_000_000));
        assert_eq!(
            parse_iso("2026-12-13T09:00:00-0530"),
            Some(1_797_152_400_000 + 330 * 60_000)
        );
    }

    #[test]
    fn rejects_garbage() {
        for s in [
            "",
            "x",
            "2026-13-01",
            "2026-02-30",
            "2026-12-13T25:00:00Z",
            "2026-12-13T09:00:00+",
            "2026-12-13T09",
            "한글한글한글한글한글",
            "2026-12-13T09:00:00Zgarbage",
        ] {
            assert_eq!(parse_iso(s), None, "{}", s);
        }
    }

    #[test]
    fn civil_round_trip() {
        for days in [-800_000i64, -1, 0, 1, 365, 20_800, 40_000, 2_000_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
    }

    #[test]
    fn formats_in_local_offset() {
        let t = 1_797_152_400_123;
        assert_eq!(fmt_clock(t, 540, true), "18:00:00.123");
        assert_eq!(fmt_datetime(t, 540), "2026-12-13 18:00:00");
        assert_eq!(fmt_date(t, -600), "2026-12-12");
        assert_eq!(fmt_offset(540), "UTC+09:00");
        assert_eq!(fmt_offset(-330), "UTC-05:30");
        assert_eq!(fmt_iso_utc(t), "2026-12-13T09:00:00.123Z");
        assert_eq!(parse_iso(&fmt_iso_ha(t)), Some(t));
    }

    #[test]
    fn epoch_numbers() {
        assert_eq!(from_epoch_number(1_797_152_400.5), Some(1_797_152_400_500));
        assert_eq!(
            from_epoch_number(1_797_152_400_000.0),
            Some(1_797_152_400_000)
        );
        assert_eq!(from_epoch_number(f64::NAN), None);
    }
}
