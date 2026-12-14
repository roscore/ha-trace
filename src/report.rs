use crate::{detect::*, time, timeline::Timeline, types::*};

pub fn plain(t: &Timeline, fs: &[Finding], l: Lang, offset: impl Fn(i64) -> i32) -> String {
    let (reason, fix) = overview(
        fs,
        l,
        !t.autos.is_empty() || !t.runs.is_empty() || t.range().is_some(),
    );
    let mut text = format!(
        "ha-trace · {}\n{}\n{}\n",
        status(verdict(fs), l),
        reason,
        fix
    );
    if let Some((a, b)) = t.range() {
        text += &format!(
            "{} – {}\n",
            time::fmt_datetime(a, offset(a)),
            time::fmt_datetime(b, offset(b))
        )
    }
    text += &format!(
        "{} {} · {} {} · {} {}\n",
        tr(l, "엔티티", "Entities"),
        t.lanes.len(),
        tr(l, "상태 변경", "Changes"),
        t.changes.len(),
        tr(l, "발견 항목", "Findings"),
        fs.len()
    );
    for f in fs {
        let level = if f.sev == Sev::Info {
            tr(l, "정보", "Info")
        } else {
            status(f.sev, l)
        };
        let pair = f
            .pair
            .as_ref()
            .map(|(a, b)| format!(" · {a} ↔ {b}"))
            .unwrap_or_default();
        text += &format!("\n[{level}] {}{pair}\n{}\n", f.reason(l), f.fix(l));
    }
    text
}

pub fn cell(s: &str) -> String {
    let guard = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", s.replace('"', "\"\""))
}
pub fn csv(t: &Timeline, fs: &[Finding], l: Lang) -> String {
    let mut s = String::from("\u{feff}time_utc,entity_id,state,cause,severity,finding,fix\r\n");
    for c in &t.changes {
        s += &format!(
            "{},{},{},{},,,\r\n",
            time::fmt_iso_utc(c.e.at),
            cell(&c.e.entity),
            cell(c.e.state.as_deref().unwrap_or("")),
            cell(&t.label(&c.cause, l))
        )
    }
    for f in fs {
        let c = f.change.map(|i| &t.changes[i]);
        let at = c
            .map(|c| c.e.at)
            .or_else(|| f.run.and_then(|i| t.runs[i].start));
        s += &format!(
            "{},{},,,{},{},{}\r\n",
            at.map(time::fmt_iso_utc).unwrap_or_default(),
            cell(c.map_or("", |x| &x.e.entity)),
            if f.sev == Sev::Info {
                tr(l, "정보", "Info")
            } else {
                status(f.sev, l)
            },
            cell(&f.reason(l)),
            cell(f.fix(l))
        )
    }
    s
}
