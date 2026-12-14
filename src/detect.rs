use crate::{
    timeline::{Cause, Timeline},
    types::*,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Clone, Copy)]
pub struct Settings {
    pub seconds: usize,
    pub count: usize,
    pub minutes: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            seconds: 60,
            count: 10,
            minutes: 5,
        }
    }
}
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Kind {
    Fight,
    Loop,
    Blocked,
    Single,
    Frequent,
}
#[derive(Debug)]
pub struct Finding {
    pub kind: Kind,
    pub sev: Sev,
    pub detail: String,
    pub change: Option<usize>,
    pub run: Option<usize>,
    pub count: usize,
    pub markers: Vec<usize>,
    pub pair: Option<(String, String)>,
}
impl Finding {
    pub fn title(&self, l: Lang) -> &'static str {
        match self.kind {
            Kind::Fight => tr(l, "자동화 충돌", "Conflicting automations"),
            Kind::Loop if self.sev == Sev::Problem => tr(l, "반복 실행 확인", "Observed loop"),
            Kind::Loop => tr(l, "반복 실행 가능성", "Possible loop"),
            Kind::Blocked => tr(l, "조건에서 중단", "Blocked by condition"),
            Kind::Single => tr(l, "단일 모드 중복 실행", "Single-mode overlap"),
            Kind::Frequent => tr(l, "잦은 실행", "Frequent runs"),
        }
    }
    pub fn reason(&self, l: Lang) -> String {
        let d = &self.detail;
        let n = self.count;
        match self.kind {
            Kind::Fight => tr(
                l,
                &format!("{d} · 켜기와 끄기 {n}회 충돌"),
                &format!("{d} · {n} on/off conflicts"),
            )
            .into(),
            Kind::Frequent => {
                tr(l, &format!("{d} · {n}회 실행"), &format!("{d} · {n} runs")).into()
            }
            _ => format!("{} · {d}", self.title(l)),
        }
    }
    pub fn fix(&self, l: Lang) -> &'static str {
        match self.kind {
            Kind::Fight => tr(
                l,
                "두 자동화의 실행 조건이 겹치지 않도록 조정하세요.",
                "Make the two automations’ conditions mutually exclusive.",
            ),
            Kind::Loop => tr(
                l,
                "순환 경로에 차단 조건을 추가하세요.",
                "Restrict the starting state or add a guard to break the cycle.",
            ),
            Kind::Blocked => tr(
                l,
                "해당 조건의 기준값과 실행 당시 상태를 비교하세요.",
                "Compare the condition to the state at run time.",
            ),
            Kind::Single => tr(
                l,
                "실행 시간을 줄이거나 대기열 모드를 검토하세요.",
                "Shorten the run or consider queued mode.",
            ),
            Kind::Frequent => tr(
                l,
                "트리거에 유지 시간이나 대기 조건을 추가하세요.",
                "Add a duration or cooldown to the trigger.",
            ),
        }
    }
}
pub fn verdict(fs: &[Finding]) -> Sev {
    fs.iter().map(|f| f.sev).max().unwrap_or(Sev::Info)
}
pub fn status(s: Sev, l: Lang) -> &'static str {
    match s {
        Sev::Info => tr(l, "정상", "Normal"),
        Sev::Warn => tr(l, "주의", "Caution"),
        Sev::Problem => tr(l, "문제", "Problem"),
    }
}
pub fn overview(fs: &[Finding], l: Lang, has_data: bool) -> (String, String) {
    let highest = verdict(fs);
    if let Some(f) = fs.iter().find(|f| f.sev == highest && f.sev != Sev::Info) {
        (f.reason(l), f.fix(l).into())
    } else if !has_data {
        (
            tr(l, "분석할 데이터가 없습니다.", "No data to analyze.").into(),
            tr(
                l,
                "파일을 추가하거나 샘플을 선택하세요.",
                "Add files or select a sample.",
            )
            .into(),
        )
    } else {
        (
            tr(
                l,
                "가져온 데이터에서 경고가 발견되지 않았습니다.",
                "No warnings in the supplied data.",
            )
            .into(),
            tr(
                l,
                "다른 시간대의 기록도 확인해 보세요.",
                "Check records from another time period too.",
            )
            .into(),
        )
    }
}

/// Count consecutive, opposite commands once per transition and unordered pair.
fn fights(t: &Timeline, s: Settings, out: &mut Vec<Finding>) {
    let mut last: BTreeMap<&String, (i64, &str, &String)> = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    for (i, c) in t.changes.iter().enumerate() {
        let entity = &c.e.entity;
        let Cause::Run(ri) = c.cause else {
            last.remove(entity);
            continue;
        };
        let r = &t.runs[ri];
        if r.script || r.id.is_empty() {
            last.remove(entity);
            continue;
        }
        let state = c.e.state.as_deref().unwrap_or("");
        if let Some((at, prev, id)) = last.insert(entity, (c.e.at, state, &r.id)) {
            if id != &r.id
                && matches!((prev, state), ("on", "off") | ("off", "on"))
                && c.e.at - at <= s.seconds as i64 * 1000
            {
                let pair = (entity, id.min(&r.id), id.max(&r.id));
                let f = pairs.entry(pair).or_insert(Finding {
                    kind: Kind::Fight,
                    sev: Sev::Warn,
                    detail: entity.clone(),
                    change: Some(i),
                    run: Some(ri),
                    count: 0,
                    markers: vec![],
                    pair: Some((id.clone(), r.id.clone())),
                });
                f.markers.push(i);
                f.count += 1;
                if f.count >= 2 {
                    f.sev = Sev::Problem
                }
            }
        }
    }
    out.extend(pairs.into_values())
}

// Iterative DFS avoids using browser stack space proportional to the automation count.
fn loops(t: &Timeline, out: &mut Vec<Finding>) {
    let mut known = BTreeSet::new();
    let mut record = |ids: Vec<&str>, run: Option<usize>| {
        let mut key = ids[..ids.len() - 1].to_vec();
        key.sort_unstable();
        if known.insert(key.join("\n")) {
            let change = run.and_then(|r| t.changes.iter().position(|c| c.cause == Cause::Run(r)));
            out.push(Finding {
                kind: Kind::Loop,
                sev: if run.is_some() {
                    Sev::Problem
                } else {
                    Sev::Warn
                },
                detail: ids.join(" → "),
                change,
                run,
                count: 1,
                markers: vec![],
                pair: None,
            });
        }
    };
    for i in 0..t.runs.len() {
        if t.runs[i].script || t.parents[i].is_none() {
            continue;
        }
        let mut seen = HashSet::new();
        let mut path = vec![];
        let mut cursor = Some(i);
        while let Some(n) = cursor {
            if !seen.insert(n) {
                break;
            }
            let r = &t.runs[n];
            if !r.script && !r.id.is_empty() {
                if path.contains(&r.id.as_str()) {
                    if r.id == t.runs[i].id {
                        path.push(&r.id);
                        path.reverse();
                        record(path, Some(i))
                    }
                    break;
                }
                path.push(&r.id)
            }
            cursor = t.parents[n]
        }
    }
    let mut edges = vec![Vec::new(); t.autos.len()];
    for (i, a) in t.autos.iter().enumerate() {
        for (j, b) in t.autos.iter().enumerate() {
            if a.writes
                .intersection(&b.triggers)
                .any(|x| !x.starts_with('!') && !x.contains('{'))
            {
                edges[i].push(j)
            }
        }
    }
    let mut color = vec![0; t.autos.len()];
    for root in 0..edges.len() {
        if color[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, 0)];
        color[root] = 1;
        while let Some(&mut (i, k)) = stack.last_mut() {
            if k == edges[i].len() {
                color[i] = 2;
                stack.pop();
                continue;
            }
            let j = edges[i][k];
            stack.last_mut().unwrap().1 += 1;
            match color[j] {
                0 => {
                    color[j] = 1;
                    stack.push((j, 0))
                }
                1 => record(
                    stack
                        .iter()
                        .skip_while(|x| x.0 != j)
                        .map(|x| t.autos[x.0].id.as_str())
                        .chain([t.autos[j].id.as_str()])
                        .collect(),
                    None,
                ),
                _ => {}
            }
        }
    }
}

pub fn detect(t: &Timeline, s: Settings) -> Vec<Finding> {
    let mut out = vec![];
    fights(t, s, &mut out);
    loops(t, &mut out);
    let mut groups = BTreeMap::new();
    for (i, r) in t.runs.iter().enumerate() {
        if !r.script {
            groups.entry(&r.id).or_insert_with(Vec::new).push(i)
        }
    }
    for (id, mut group) in groups {
        group.sort_by_key(|&i| t.runs[i].start);
        let mut until = None;
        let blocks = group
            .iter()
            .filter(|&&i| t.runs[i].blocked().is_some())
            .count();
        let mut times = vec![];
        let (mut lo, mut peak) = (0, (0, 0));
        for i in group {
            let r = &t.runs[i];
            let finding = |kind, sev, detail| Finding {
                kind,
                sev,
                detail,
                change: None,
                run: Some(i),
                count: 1,
                markers: vec![],
                pair: None,
            };
            if let Some(step) = r.blocked() {
                out.push(finding(
                    Kind::Blocked,
                    if blocks >= 3 && !id.is_empty() {
                        Sev::Warn
                    } else {
                        Sev::Info
                    },
                    format!("{} · {} {}", r.alias, step.path, step.text),
                ))
            }
            let ignored =
                r.execution.contains("failed_single") || r.execution.contains("already_running");
            if ignored
                || (!id.is_empty() && r.mode == "single" && r.start.is_some() && r.start < until)
            {
                out.push(finding(Kind::Single, Sev::Warn, r.alias.clone()))
            }
            if ignored || id.is_empty() {
                continue;
            }
            until = until.max(r.end);
            if let Some(at) = r.start {
                times.push(at);
                while at - times[lo] > s.minutes as i64 * 60_000 {
                    lo += 1
                }
                if times.len() - lo > peak.0 {
                    peak = (times.len() - lo, i)
                }
            }
        }
        if peak.0 >= s.count.max(1) {
            out.push(Finding {
                kind: Kind::Frequent,
                sev: if peak.0 >= s.count.saturating_mul(3) {
                    Sev::Problem
                } else {
                    Sev::Warn
                },
                detail: t.runs[peak.1].alias.clone(),
                change: None,
                run: Some(peak.1),
                count: peak.0,
                markers: vec![],
                pair: None,
            })
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.sev));
    out
}
