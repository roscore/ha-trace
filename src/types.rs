//! Small shared types and tolerant JSON accessors (none of these can panic).

pub type Json = serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    Ko,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ko => "ko",
            Lang::En => "en",
        }
    }
    pub fn flip(self) -> Lang {
        match self {
            Lang::Ko => Lang::En,
            Lang::En => Lang::Ko,
        }
    }
}

/// Pick a string by language (Korean first, English second).
pub fn tr<'a>(l: Lang, ko: &'a str, en: &'a str) -> &'a str {
    match l {
        Lang::Ko => ko,
        Lang::En => en,
    }
}

/// The three ids Home Assistant attaches to every state change / run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CtxIds {
    pub id: Option<String>,
    pub parent: Option<String>,
    pub user: Option<String>,
}

impl CtxIds {
    pub fn is_empty(&self) -> bool {
        self.id.is_none() && self.parent.is_none() && self.user.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sev {
    Info,
    Warn,
    Problem,
}

// ---------------------------------------------------------------- JSON helpers

/// Object member that is present and not null.
pub fn jget<'a>(v: &'a Json, k: &str) -> Option<&'a Json> {
    v.as_object()
        .and_then(|o| o.get(k))
        .filter(|x| !x.is_null())
}

pub fn jstr<'a>(v: &'a Json, k: &str) -> Option<&'a str> {
    jget(v, k).and_then(|x| x.as_str())
}

/// String / number / bool rendered as text (None for null, arrays, objects).
pub fn jtext(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        Json::Bool(b) => Some(if *b { "true".into() } else { "false".into() }),
        _ => None,
    }
}

/// Like `jtext` but YAML booleans become the HA states they usually stand for.
pub fn state_text(v: &Json) -> Option<String> {
    match v {
        Json::Bool(b) => Some(if *b { "on".into() } else { "off".into() }),
        other => jtext(other),
    }
}

pub fn jtext_at(v: &Json, k: &str) -> Option<String> {
    jget(v, k).and_then(jtext)
}

/// A single value or a list, always as a list of references.
pub fn as_list(v: &Json) -> Vec<&Json> {
    match v {
        Json::Array(a) => a.iter().collect(),
        Json::Null => Vec::new(),
        other => vec![other],
    }
}

/// Strings from a string / comma separated string / array.
pub fn str_list(v: &Json) -> Vec<String> {
    let mut out = Vec::new();
    match v {
        Json::String(s) => {
            if s.contains("{{") || s.contains("{%") {
                out.push(s.trim().to_string());
            } else {
                for p in s.split(',') {
                    let p = p.trim();
                    if !p.is_empty() {
                        out.push(p.to_string());
                    }
                }
            }
        }
        Json::Array(a) => {
            for x in a {
                out.extend(str_list(x));
            }
        }
        Json::Number(_) | Json::Bool(_) => {
            if let Some(t) = jtext(v) {
                out.push(t);
            }
        }
        _ => {}
    }
    out
}

pub fn ctx_from(v: &Json) -> CtxIds {
    CtxIds {
        id: jtext_at(v, "id"),
        parent: jtext_at(v, "parent_id"),
        user: jtext_at(v, "user_id"),
    }
}

/// Shorten long ids for display: first 8 characters.
pub fn short_id(s: &str) -> String {
    s.chars().take(8).collect()
}

/// Shorten a context id for display: ULIDs share their time prefix, so show the tail.
pub fn short_ctx(s: &str) -> String {
    let n = s.chars().count();
    if n <= 10 {
        s.to_string()
    } else {
        let tail: String = s.chars().skip(n - 8).collect();
        format!("…{}", tail)
    }
}

/// Cut a string to `n` characters with an ellipsis.
pub fn clip(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut o: String = s.chars().take(n.saturating_sub(1)).collect();
        o.push('…');
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_are_tolerant() {
        let v: Json = serde_json::json!({"a": "x, y", "b": ["p", 3], "c": null, "d": true});
        assert_eq!(jstr(&v, "a"), Some("x, y"));
        assert_eq!(jstr(&v, "c"), None);
        assert_eq!(str_list(&v["a"]), vec!["x", "y"]);
        assert_eq!(str_list(&v["b"]), vec!["p", "3"]);
        assert_eq!(state_text(&v["d"]).as_deref(), Some("on"));
        assert_eq!(as_list(&Json::Null).len(), 0);
        assert_eq!(as_list(&v["a"]).len(), 1);
        assert_eq!(clip("가나다라마바사", 4), "가나다…");
        assert_eq!(short_id("0123456789"), "01234567");
        assert_eq!(short_ctx("01HDEMOSAMPLECTX0000000007"), "…00000007");
    }
}
