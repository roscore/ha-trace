use crate::{
    automation::{self, Automation},
    logbook::{timestamp, Entry},
    types::*,
};

#[derive(Clone, Debug, Default)]
pub struct Step {
    pub path: String,
    pub text: String,
    pub pass: Option<bool>,
    pub condition: bool,
    pub at: Option<i64>,
}
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub id: String,
    pub alias: String,
    pub entity: String,
    pub mode: String,
    pub ctx: CtxIds,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub trigger: String,
    pub steps: Vec<Step>,
    pub execution: String,
    pub last: String,
    pub script: bool,
    pub traced: bool,
}
impl Run {
    pub fn parse(root: &Json, entries: &mut Vec<Entry>) -> Self {
        let v = if jget(&root["trace"], "trace").is_some()
            || jget(&root["trace"], "item_id").is_some()
            || jget(&root["trace"], "timestamp").is_some()
            || jget(&root["trace"], "script_execution").is_some()
        {
            &root["trace"]
        } else {
            root
        };
        let cfg = &v["config"];
        let get = |key: &str| jtext_at(v, key).unwrap_or_default();
        let mut run = Self {
            id: jtext_at(v, "item_id")
                .or_else(|| jtext_at(cfg, "id"))
                .unwrap_or_default(),
            alias: jtext_at(cfg, "alias")
                .or_else(|| jtext_at(v, "alias"))
                .unwrap_or_default(),
            mode: jtext_at(cfg, "mode")
                .or_else(|| jtext_at(v, "mode"))
                .unwrap_or_default(),
            ctx: ctx_from(&v["context"]),
            start: timestamp(&v["timestamp"]["start"]).or_else(|| timestamp(&v["timestamp"])),
            end: timestamp(&v["timestamp"]["finish"]).or_else(|| timestamp(&v["timestamp"]["end"])),
            trigger: get("trigger"),
            execution: get("script_execution"),
            last: get("last_step"),
            script: v["domain"] == "script",
            traced: true,
            ..Self::default()
        };
        if run.ctx.id.is_none() && root["context"].is_object() {
            run.ctx = ctx_from(&root["context"])
        }
        if run.trigger.is_empty() {
            run.trigger = jtext_at(&v["trigger"], "description").unwrap_or_default()
        }
        if let Some(paths) = v["trace"].as_object() {
            for (key, items) in paths {
                for item in as_list(items) {
                    let path = jstr(item, "path").unwrap_or(key);
                    let vars = &item["changed_variables"];
                    if let Some(entity) = jstr(&vars["this"], "entity_id") {
                        run.entity = entity.into()
                    }
                    if run.alias.is_empty() {
                        run.alias = jtext_at(&vars["this"]["attributes"], "friendly_name")
                            .unwrap_or_default()
                    }
                    if run.ctx.id.is_none() && vars["context"].is_object() {
                        run.ctx = ctx_from(&vars["context"])
                    }
                    let at = timestamp(&item["timestamp"]);
                    if let Some(time) = at {
                        run.start = Some(run.start.unwrap_or(time).min(time))
                    }
                    if path.starts_with("trigger") || vars["trigger"].is_object() {
                        let t = &vars["trigger"];
                        if run.trigger.is_empty() {
                            run.trigger =
                                jtext_at(t, "description").unwrap_or_else(|| automation::summary(t))
                        }
                        if let Some(mut e) = Entry::parse(&t["to_state"]) {
                            if e.entity.is_empty() {
                                e.entity = jtext_at(t, "entity_id").unwrap_or_default()
                            }
                            if run.ctx.parent.is_none() {
                                run.ctx.parent = e.ctx.id.clone()
                            }
                            entries.push(e);
                        }
                        if path.starts_with("trigger") {
                            continue;
                        }
                    }
                    let result = &item["result"];
                    let pass = result["result"].as_bool().or_else(|| result.as_bool());
                    let config = automation::step(cfg, path);
                    let condition = path.starts_with("condition")
                        || path.contains("/conditions/")
                        || path.contains("/if/")
                        || config["condition"].is_string();
                    let params = jget(result, "params").unwrap_or(result);
                    let mut text = automation::summary(config);
                    if text.is_empty() && !condition {
                        text = automation::summary(vars)
                    }
                    if let Some(s) = jstr(params, "service") {
                        let mut service = s.to_owned();
                        if let Some(domain) = jstr(params, "domain") {
                            service = format!("{domain}.{s}")
                        }
                        let ids = automation::targets(params)
                            .into_iter()
                            .collect::<Vec<_>>()
                            .join(", ");
                        if !ids.is_empty() {
                            service.push_str(&format!(" → {ids}"))
                        }
                        text = service;
                    } else if text.is_empty() {
                        text = jtext_at(item, "description")
                            .unwrap_or_else(|| automation::summary(result));
                    }
                    if let Some(err) = jtext_at(item, "error") {
                        text.push_str(&format!(" · {err}"))
                    }
                    run.steps.push(Step {
                        path: path.into(),
                        text,
                        pass,
                        condition,
                        at,
                    });
                }
            }
        }
        run.steps.sort_by_key(|s| s.at);
        if run.ctx.id.as_deref() == Some("") {
            run.ctx.id = None
        }
        if run.id.is_empty() {
            run.id = if run.entity.is_empty() {
                run.alias.clone()
            } else {
                run.entity.clone()
            }
        }
        if run.execution.contains("failed_condition")
            && !run
                .steps
                .iter()
                .any(|s| s.condition && s.pass == Some(false))
        {
            if let Some(s) = run
                .steps
                .iter_mut()
                .rev()
                .find(|s| s.path == run.last || (run.last.is_empty() && s.condition))
            {
                s.condition = true;
                s.pass = Some(false);
                return run;
            }
            let path = if run.last.is_empty() {
                "condition"
            } else {
                &run.last
            };
            run.steps.push(Step {
                path: path.into(),
                text: automation::summary(automation::step(cfg, path)),
                pass: Some(false),
                condition: true,
                at: run.end,
            });
        }
        run
    }
    pub fn enrich(&mut self, autos: &[Automation]) {
        let a = autos
            .iter()
            .find(|a| a.id == self.id && !self.id.is_empty())
            .or_else(|| {
                autos
                    .iter()
                    .find(|a| a.matches(&self.entity) || a.matches(&self.alias))
            });
        if let Some(a) = a {
            self.id = a.id.clone();
            if self.alias.is_empty() || self.alias == self.entity {
                self.alias = a.alias.clone()
            }
            if self.mode.is_empty() {
                self.mode = a.mode.clone()
            }
            for s in &mut self.steps {
                let cfg = automation::step(&a.config, &s.path);
                s.condition |= cfg["condition"].is_string();
                if s.text.is_empty() {
                    s.text = automation::summary(cfg)
                }
            }
        }
        if self.alias.is_empty() {
            self.alias = self.id.clone()
        }
    }
    pub fn blocked(&self) -> Option<&Step> {
        // A false alternative inside a successful choose/or isn't a stopped run.
        self.steps.iter().rev().find(|s| {
            s.condition
                && s.pass == Some(false)
                && (self.execution.contains("failed_condition")
                    || s.path == self.last
                    || (s.path.starts_with("condition")
                        && !self.steps.iter().any(|x| !x.condition)
                        && !self.steps.iter().any(|x| {
                            s.path.starts_with(&format!("{}/", x.path)) && x.pass == Some(true)
                        })))
        })
    }
}
