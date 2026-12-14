use crate::{time, types::*};

pub fn timestamp(v: &Json) -> Option<i64> {
    v.as_str()
        .and_then(time::parse_iso)
        .or_else(|| v.as_f64().and_then(time::from_epoch_number))
}
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub at: i64,
    pub entity: String,
    pub name: String,
    pub state: Option<String>,
    pub ctx: CtxIds,
    pub source: String,
    pub source_name: String,
    pub call: String,
}
impl Entry {
    pub fn parse(v: &Json) -> Option<Self> {
        let at = ["when", "last_changed", "last_updated", "time_fired"]
            .iter()
            .find_map(|k| timestamp(&v[*k]))?;
        let get = |k: &str| jstr(v, k).unwrap_or_default().to_owned();
        let mut ctx = ctx_from(&v["context"]);
        ctx.id = ctx
            .id
            .or_else(|| jtext_at(v, "context_id"))
            .filter(|s| !s.is_empty());
        ctx.parent = ctx
            .parent
            .or_else(|| jtext_at(v, "context_parent_id"))
            .filter(|s| !s.is_empty());
        ctx.user = ctx
            .user
            .or_else(|| jtext_at(v, "context_user_id"))
            .filter(|s| !s.is_empty());
        let domain = get("context_domain");
        let mut call = get("context_service");
        if !call.is_empty() && !domain.is_empty() && !call.contains('.') {
            call = format!("{domain}.{call}")
        }
        let mut source = get("context_entity_id");
        let source_name = get("context_name");
        let event = get("context_event_type");
        if source.is_empty()
            && !source_name.is_empty()
            && (matches!(domain.as_str(), "automation" | "script" | "scene")
                || event == "automation_triggered"
                || event == "script_started")
        {
            let kind = if event == "automation_triggered" {
                "automation"
            } else if event == "script_started" {
                "script"
            } else {
                &domain
            };
            source = format!("{kind}.{source_name}")
        }
        Some(Self {
            at,
            entity: get("entity_id"),
            name: jstr(&v["attributes"], "friendly_name")
                .or_else(|| jstr(v, "name"))
                .unwrap_or_default()
                .into(),
            state: state_text(&v["state"]),
            ctx,
            source,
            source_name,
            call,
        })
    }
    pub fn run_marker(&self) -> bool {
        self.state.is_none() && self.entity.starts_with("automation.")
    }
}
