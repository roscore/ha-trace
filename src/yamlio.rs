//! YAML and JSON text -> `Json` trees, with line/column on syntax errors and no panics.
//!
//! YAML goes through `serde_yaml` (libyaml rules, anchors, merge keys). Home Assistant's custom
//! tags (`!input`, `!secret`, `!include` ...) are kept as opaque strings such as `"!input motion"`.

use crate::types::Json;
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: Option<usize>,
    pub msg: String,
}

fn trim_loc(msg: &str) -> String {
    let cut = msg.find(" at line ").unwrap_or(msg.len());
    msg[..cut].trim().to_string()
}

/// Remove a UTF-8 byte-order mark if present.
pub fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

pub fn parse_json(text: &str) -> Result<Json, ParseError> {
    serde_json::from_str::<Json>(strip_bom(text)).map_err(|e| ParseError {
        line: e.line().max(1),
        col: if e.column() > 0 {
            Some(e.column())
        } else {
            None
        },
        msg: trim_loc(&e.to_string()),
    })
}

fn key_string(k: &serde_yaml::Value, depth: usize) -> String {
    use serde_yaml::Value as Y;
    match k {
        Y::String(s) => s.clone(),
        Y::Bool(b) => b.to_string(),
        Y::Number(n) => n.to_string(),
        Y::Null => "null".to_string(),
        other => serde_json::to_string(&to_json(other, depth + 1)).unwrap_or_default(),
    }
}

fn to_json(v: &serde_yaml::Value, depth: usize) -> Json {
    use serde_yaml::Value as Y;
    if depth > 160 {
        return Json::Null;
    }
    match v {
        Y::Null => Json::Null,
        Y::Bool(b) => Json::Bool(*b),
        Y::Number(n) => {
            if let Some(i) = n.as_i64() {
                Json::from(i)
            } else if let Some(u) = n.as_u64() {
                Json::from(u)
            } else if let Some(f) = n.as_f64() {
                serde_json::Number::from_f64(f)
                    .map(Json::Number)
                    .unwrap_or_else(|| Json::String(n.to_string()))
            } else {
                Json::String(n.to_string())
            }
        }
        Y::String(s) => Json::String(s.clone()),
        Y::Sequence(a) => Json::Array(a.iter().map(|x| to_json(x, depth + 1)).collect()),
        Y::Mapping(m) => {
            let mut o = serde_json::Map::new();
            for (k, val) in m {
                o.insert(key_string(k, depth), to_json(val, depth + 1));
            }
            Json::Object(o)
        }
        Y::Tagged(t) => match to_json(&t.value, depth + 1) {
            Json::String(s) => Json::String(format!("{} {}", t.tag, s)),
            Json::Null => Json::String(t.tag.to_string()),
            other => Json::String(format!("{} {}", t.tag, other)),
        },
    }
}

fn conv_err(e: serde_yaml::Error) -> ParseError {
    let (line, col) = match e.location() {
        Some(l) => (l.line().max(1), Some(l.column())),
        None => (1, None),
    };
    ParseError {
        line,
        col,
        msg: trim_loc(&e.to_string()),
    }
}

/// Parse every document of a YAML stream. Empty input yields no documents.
pub fn parse_yaml(text: &str) -> Result<Vec<Json>, ParseError> {
    let text = strip_bom(text);
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for doc in serde_yaml::Deserializer::from_str(text) {
        let mut v = serde_yaml::Value::deserialize(doc).map_err(conv_err)?;
        let _ = v.apply_merge();
        out.push(to_json(&v, 0));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_error_has_line_number() {
        let text = "- alias: ok\n  trigger: []\n- alias: bad\n  action: do: it\n";
        let e = parse_yaml(text).unwrap_err();
        assert_eq!(e.line, 4, "{:?}", e);
        assert!(e.col.is_some());
        assert!(!e.msg.is_empty());
    }

    #[test]
    fn yaml_tab_indent_error_line() {
        let text = "a:\n  b: 1\n\tc: 2\n";
        let e = parse_yaml(text).unwrap_err();
        assert_eq!(e.line, 3, "{:?}", e);
    }

    #[test]
    fn json_error_has_line_number() {
        let e = parse_json("{\n  \"a\": 1,\n  \"b\": ,\n}").unwrap_err();
        assert_eq!(e.line, 3, "{:?}", e);
        assert!(e.col.is_some());
        let e = parse_json("[1, 2").unwrap_err();
        assert_eq!(e.line, 1);
    }

    #[test]
    fn yaml_ha_features() {
        let text = "# comment\n- id: '1'\n  alias: \"Quoted: yes\"\n  description: |\n    line one\n    line two\n  triggers:\n    - trigger: state\n      entity_id: [light.a, light.b]\n      to: 'on'\n  conditions: []\n  actions:\n    - action: light.turn_on\n      target: {entity_id: !input lamp}\n      data: {note: !secret hush}\n  mode: single\n";
        let docs = parse_yaml(text).unwrap();
        let a = &docs[0][0];
        assert_eq!(a["alias"], "Quoted: yes");
        assert_eq!(a["description"], "line one\nline two\n");
        assert_eq!(a["triggers"][0]["entity_id"][1], "light.b");
        assert_eq!(a["actions"][0]["target"]["entity_id"], "!input lamp");
        assert_eq!(a["actions"][0]["data"]["note"], "!secret hush");
    }

    #[test]
    fn yaml_multi_doc_empty_and_garbage() {
        assert_eq!(parse_yaml("").unwrap().len(), 0);
        assert_eq!(parse_yaml("a: 1\n---\nb: 2\n").unwrap().len(), 2);
        // anchors and merge keys
        let d = parse_yaml("base: &b {x: 1}\nuse:\n  <<: *b\n  y: 2\n").unwrap();
        assert_eq!(d[0]["use"]["x"], 1);
        for garbage in [
            "\u{0}\u{1}",
            "{{{{",
            "[[[[",
            "- - - -",
            "a: &x [*x]",
            "\"unterminated",
            "? ? ?",
        ] {
            let _ = parse_yaml(garbage);
            let _ = parse_json(garbage);
        }
    }
}
