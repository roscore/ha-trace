use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct Automation {
    pub id: String,
    pub alias: String,
    pub mode: String,
    pub triggers: BTreeSet<String>,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub config: Json,
}

pub fn field<'a>(v: &'a Json, key: &str) -> &'a Json {
    jget(v, key).unwrap_or(&v[format!("{key}s")])
}
pub fn service(v: &Json) -> Option<&str> {
    jstr(v, "action")
        .or_else(|| jstr(v, "service"))
        .or_else(|| v.as_str().filter(|s| s.contains('.')))
}

pub fn targets(v: &Json) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for obj in [v, &v["target"], &v["data"], &v["service_data"]] {
        for (key, prefix) in [
            ("entity_id", ""),
            ("device_id", "device:"),
            ("area_id", "area:"),
        ] {
            for id in str_list(&obj[key]) {
                out.insert(format!("{prefix}{id}"));
            }
        }
    }
    out
}
pub fn action_targets(v: &Json) -> BTreeSet<String> {
    let mut out = targets(v);
    if let Some(s) = service(v) {
        if (s.starts_with("script.") || s.starts_with("scene."))
            && !matches!(
                s,
                "script.turn_on"
                    | "script.turn_off"
                    | "script.toggle"
                    | "script.reload"
                    | "scene.turn_on"
                    | "scene.apply"
                    | "scene.create"
                    | "scene.reload"
            )
        {
            out.insert(s.to_owned());
        }
    }
    out.extend(str_list(&v["scene"]));
    out
}

fn collect(v: &Json, read: bool, a: &mut Automation) {
    for item in as_list(v) {
        if item["enabled"] == false {
            continue;
        }
        if read || jget(item, "condition").is_some() {
            a.reads.extend(targets(item));
        } else {
            a.writes.extend(action_targets(item));
        }
        if let Some(obj) = item.as_object() {
            for (key, child) in obj {
                match key.as_str() {
                    "if" | "conditions" | "and" | "or" | "not" | "while" | "until"
                    | "wait_for_trigger" => collect(child, true, a),
                    "then" | "else" | "choose" | "sequence" | "default" | "parallel" | "repeat" => {
                        collect(child, read, a)
                    }
                    _ => {}
                }
            }
        }
    }
}
impl Automation {
    pub fn parse(v: &Json) -> Option<Self> {
        if !v.is_object() || field(v, "action").is_null() {
            return None;
        }
        let id = jtext_at(v, "id")
            .or_else(|| jtext_at(v, "alias"))
            .unwrap_or_default();
        let mut a = Self {
            alias: jtext_at(v, "alias").unwrap_or_else(|| id.clone()),
            id,
            mode: jstr(v, "mode").unwrap_or("single").into(),
            config: v.clone(),
            ..Self::default()
        };
        for t in as_list(field(v, "trigger")) {
            if t["enabled"] != false {
                a.triggers.extend(targets(t));
            }
        }
        a.reads = a.triggers.clone();
        collect(field(v, "condition"), true, &mut a);
        collect(field(v, "action"), false, &mut a);
        Some(a)
    }
    pub fn matches(&self, key: &str) -> bool {
        !key.is_empty()
            && (self.id == key
                || self.alias == key
                || key
                    .strip_prefix("automation.")
                    .is_some_and(|s| s == self.id))
    }
}
pub type Matrix = BTreeMap<String, Vec<(bool, bool)>>;
pub fn matrix(autos: &[Automation]) -> Matrix {
    let mut rows = Matrix::new();
    for (i, a) in autos.iter().enumerate() {
        for id in a.reads.union(&a.writes) {
            rows.entry(id.clone())
                .or_insert_with(|| vec![(false, false); autos.len()])[i] =
                (a.reads.contains(id), a.writes.contains(id));
        }
    }
    rows
}

// Resolve a trace path into the corresponding configuration step, including nested sequences.
pub fn step<'a>(config: &'a Json, path: &str) -> &'a Json {
    let mut v = config;
    for part in path.split('/') {
        if let Ok(n) = part.parse::<usize>() {
            if v.is_array() || n != 0 {
                v = &v[n]
            }
        } else {
            v = field(v, part)
        }
    }
    v
}
pub fn summary(v: &Json) -> String {
    if let Some(x) = jtext_at(v, "alias").or_else(|| jtext(v)) {
        return x;
    }
    let mut parts = Vec::new();
    if let Some(s) = service(v)
        .or_else(|| jstr(v, "condition"))
        .or_else(|| jstr(v, "platform"))
        .or_else(|| jstr(v, "trigger"))
    {
        parts.push(s.into());
    }
    parts.extend(action_targets(v));
    for k in [
        "state",
        "to",
        "above",
        "below",
        "before",
        "after",
        "value_template",
        "delay",
        "event",
        "stop",
    ] {
        if let Some(s) = state_text(&v[k]) {
            parts.push(format!("{k} = {s}"))
        }
    }
    parts.join(" · ")
}
