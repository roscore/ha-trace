use crate::{automation::Automation, logbook::Entry, trace::Run, types::*, yamlio::*};
use std::collections::{HashMap, HashSet};

#[derive(Default, Clone, Debug)]
pub struct Input {
    pub autos: Vec<Automation>,
    pub runs: Vec<Run>,
    pub entries: Vec<Entry>,
}
impl Input {
    pub fn kind(&self, l: Lang) -> &'static str {
        if !self.runs.is_empty() {
            tr(l, "추적", "Trace")
        } else if !self.entries.is_empty() {
            tr(l, "로그·기록", "Log / history")
        } else {
            "YAML"
        }
    }
    fn add(&mut self, v: &Json) {
        if let Some(arr) = v.as_array() {
            for item in arr {
                self.add(item)
            }
        } else if v["trace"].is_object() || jget(v, "script_execution").is_some() {
            self.runs.push(Run::parse(v, &mut self.entries));
            for e in as_list(&v["logbookEntries"])
                .into_iter()
                .chain(as_list(&v["logbook_entries"]))
            {
                if let Some(e) = Entry::parse(e) {
                    self.entries.push(e)
                }
            }
        } else if let Some(e) = Entry::parse(v) {
            self.entries.push(e)
        } else if let Some(a) = Automation::parse(v) {
            self.autos.push(a)
        } else if let Some(a) = jget(v, "automation") {
            self.add(a)
        }
    }
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let mut data = Self::default();
        let s = strip_bom(text);
        if s.trim_start().starts_with(['[', '{']) {
            match parse_json(s) {
                Ok(v) => data.add(&v),
                Err(e) => {
                    // Flow-style YAML may start with a JSON delimiter.
                    let Ok(docs) = parse_yaml(s) else {
                        return Err(e);
                    };
                    for v in docs {
                        data.add(&v)
                    }
                    if data.autos.is_empty() {
                        return Err(e);
                    }
                }
            }
        } else {
            for v in parse_yaml(s)? {
                data.add(&v)
            }
        }
        if data.autos.is_empty() && data.entries.is_empty() && data.runs.is_empty() {
            return Err(ParseError {
                line: 1,
                col: None,
                msg: String::new(),
            });
        }
        Ok(data)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cause {
    Run(usize),
    User(String),
    Service(String),
    Unknown,
}
#[derive(Debug)]
pub struct Change {
    pub e: Entry,
    pub cause: Cause,
    pub prev: Option<String>,
}
#[derive(Default, Debug)]
pub struct Timeline {
    pub autos: Vec<Automation>,
    pub runs: Vec<Run>,
    pub changes: Vec<Change>,
    pub lanes: Vec<String>,
    pub run_lanes: Vec<String>,
    pub parents: Vec<Option<usize>>,
}

fn context_run<'a>(
    mut key: Option<&'a str>,
    ids: &HashMap<&str, usize>,
    parents: &HashMap<&'a str, &'a str>,
) -> Option<usize> {
    let mut seen = HashSet::new();
    while let Some(id) = key {
        if let Some(i) = ids.get(id) {
            return Some(*i);
        }
        if !seen.insert(id) {
            break;
        }
        key = parents.get(id).copied()
    }
    None
}
impl Timeline {
    pub fn merge<'a>(parts: impl IntoIterator<Item = &'a Input>) -> Self {
        let mut t = Self::default();
        let mut entries = vec![];
        let mut ids = HashMap::new();
        for p in parts {
            for a in &p.autos {
                if !a.id.is_empty() && t.autos.iter().any(|x| x.id == a.id) {
                    continue;
                }
                let mut a = a.clone();
                if a.id.is_empty() {
                    a.id = format!("#{}", t.autos.len() + 1);
                    a.alias = a.id.clone()
                }
                t.autos.push(a)
            }
            entries.extend(p.entries.iter().cloned());
            for r in &p.runs {
                if let Some(id) = r.ctx.id.as_deref().filter(|s| !s.is_empty()) {
                    if ids.contains_key(id) {
                        continue;
                    }
                    ids.insert(id, t.runs.len());
                }
                t.runs.push(r.clone())
            }
        }
        for r in &mut t.runs {
            r.enrich(&t.autos)
        }
        // Prefer the copy with a context when history and trace snapshots overlap.
        entries.sort_by_key(|e| (e.at, !e.run_marker(), e.ctx.is_empty(), e.source.is_empty()));
        let mut parents = HashMap::new();
        let mut sources = HashMap::new();
        let mut direct = HashMap::new();
        for (n, e) in entries.iter().enumerate() {
            let cid = e.ctx.id.as_deref();
            if let Some(id) = cid {
                if let Some(p) = e.ctx.parent.as_deref() {
                    parents.insert(id, p);
                }
                if !e.call.is_empty() {
                    sources
                        .entry(id)
                        .or_insert_with(|| Cause::Service(e.call.clone()));
                }
                if let Some(u) = &e.ctx.user {
                    sources.insert(id, Cause::User(short_id(u)));
                }
            }
            let (key, name) =
                if e.run_marker() || (e.state.is_none() && e.entity.starts_with("script.")) {
                    (&e.entity, &e.name)
                } else {
                    (&e.source, &e.source_name)
                };
            if key.starts_with("automation.") || key.starts_with("script.") {
                // A logbook change can name its parent run while carrying a new
                // context of its own. Do not count this as another invocation.
                if e.state.is_some() && !cid.is_some_and(|id| ids.contains_key(id)) {
                    if let Some(&i) = e.ctx.parent.as_deref().and_then(|id| ids.get(id)) {
                        let parent = &t.runs[i];
                        if parent.entity == *key
                            || parent.id == *key
                            || key.split_once('.').is_some_and(|(domain, id)| {
                                parent.id == id && parent.script == (domain == "script")
                            })
                            || (!name.is_empty()
                                && parent.alias == *name
                                && parent.script == key.starts_with("script."))
                        {
                            direct.insert(n, Cause::Run(i));
                            if let Some(id) = cid {
                                ids.insert(id, i);
                            }
                            continue;
                        }
                    }
                }
                let index = if let Some(&i) = cid.and_then(|id| ids.get(id)) {
                    let r: &mut Run = &mut t.runs[i];
                    if r.entity.is_empty() {
                        r.entity = key.clone()
                    }
                    if r.id.is_empty() {
                        r.id = key.clone()
                    }
                    if !name.is_empty() && (r.alias.is_empty() || r.alias == r.id) {
                        r.alias = name.clone()
                    }
                    r.enrich(&t.autos);
                    if r.ctx.parent.is_none() && r.ctx.id == e.ctx.id {
                        r.ctx.parent = e.ctx.parent.clone()
                    }
                    if r.start.is_none() {
                        r.start = Some(e.at)
                    }
                    i
                } else {
                    let i = t.runs.len();
                    let mut r = Run {
                        id: key.clone(),
                        entity: key.clone(),
                        alias: name.clone(),
                        start: Some(e.at),
                        ctx: e.ctx.clone(),
                        script: key.starts_with("script."),
                        ..Run::default()
                    };
                    r.enrich(&t.autos);
                    t.runs.push(r);
                    if let Some(id) = cid {
                        ids.insert(id, i);
                    }
                    i
                };
                direct.insert(n, Cause::Run(index));
            } else if !key.is_empty() || e.entity.starts_with("scene.") && e.state.is_none() {
                let key = if key.is_empty() { &e.entity } else { key };
                let cause = Cause::Service(format!("{} {}", key, e.call).trim().into());
                if let Some(id) = cid {
                    sources.insert(id, cause.clone());
                }
                direct.insert(n, cause);
            }
        }
        for r in &t.runs {
            if let (Some(id), Some(p)) = (&r.ctx.id, &r.ctx.parent) {
                parents.insert(id, p);
            }
        }
        t.parents = t
            .runs
            .iter()
            .map(|r| context_run(r.ctx.parent.as_deref(), &ids, &parents))
            .collect();
        let mut previous: HashMap<&str, String> = HashMap::new();
        let mut seen = HashSet::new();
        for (n, e) in entries.iter().enumerate() {
            let Some(state) = &e.state else { continue };
            if e.entity.is_empty() || !seen.insert((&e.entity, e.at, state)) {
                continue;
            }
            let cid = e.ctx.id.as_deref();
            let parent = e.ctx.parent.as_deref();
            let cause = cid
                .and_then(|id| ids.get(id).copied())
                .map(Cause::Run)
                .or_else(|| direct.get(&n).cloned())
                .or_else(|| e.ctx.user.as_deref().map(|u| Cause::User(short_id(u))))
                .or_else(|| {
                    cid.and_then(|id| {
                        sources
                            .get(id)
                            .filter(|c| matches!(c, Cause::User(_)))
                            .cloned()
                    })
                })
                .or_else(|| context_run(parent, &ids, &parents).map(Cause::Run))
                .or_else(|| cid.and_then(|id| sources.get(id).cloned()))
                .or_else(|| parent.and_then(|id| sources.get(id).cloned()))
                .or_else(|| (!e.call.is_empty()).then(|| Cause::Service(e.call.clone())))
                .unwrap_or(Cause::Unknown);
            let prev = previous.insert(&e.entity, state.clone());
            if prev.is_none() {
                t.lanes.push(e.entity.clone())
            }
            t.changes.push(Change {
                e: e.clone(),
                cause,
                prev,
            });
        }
        if t.changes.is_empty() {
            let mut ids = HashSet::new();
            for r in &t.runs {
                if r.start.is_some() && ids.insert(&r.id) {
                    t.run_lanes.push(r.id.clone())
                }
            }
        }
        t
    }
    pub fn rows(&self) -> &[String] {
        if self.lanes.is_empty() {
            &self.run_lanes
        } else {
            &self.lanes
        }
    }
    pub fn range(&self) -> Option<(i64, i64)> {
        let times = self
            .changes
            .iter()
            .map(|c| c.e.at)
            .chain(self.runs.iter().flat_map(|r| [r.start, r.end]).flatten());
        Some((times.clone().min()?, times.max()?))
    }
    pub fn label(&self, c: &Cause, l: Lang) -> String {
        match c {
            Cause::Run(i) => {
                let r = &self.runs[*i];
                format!(
                    "{} · {} ({})",
                    if r.script {
                        tr(l, "스크립트", "Script")
                    } else {
                        tr(l, "자동화", "Automation")
                    },
                    r.alias,
                    r.id
                )
            }
            Cause::User(id) => format!("{} · {id}", tr(l, "사용자", "User")),
            Cause::Service(s) => format!(
                "{} · {s}",
                if s.starts_with("scene.") {
                    tr(l, "장면", "Scene")
                } else {
                    tr(l, "서비스", "Service")
                }
            ),
            Cause::Unknown => tr(l, "알 수 없음", "Unknown").into(),
        }
    }
}
