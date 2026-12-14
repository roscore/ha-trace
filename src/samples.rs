//! Synthetic fixtures go through the same import path as dropped files.
use crate::{time::fmt_iso_utc, types::*};
use serde_json::json;

pub const LIGHT: &str = "light.living_room";
const MOTION: &str = "binary_sensor.motion_hall";
const NIGHT: &str = "input_boolean.night_mode";
const FAN: &str = "switch.fan_bedroom";
const DOOR: &str = "binary_sensor.entry";
const TEMP: &str = "sensor.room_temperature";

pub fn name(id: &str, l: Lang) -> &str {
    match id {
        LIGHT => tr(l, "거실 조명", "Living room light"),
        MOTION => tr(l, "복도 모션 센서", "Hall motion"),
        NIGHT => tr(l, "야간 모드", "Night mode"),
        FAN => tr(l, "침실 선풍기", "Bedroom fan"),
        DOOR => tr(l, "현관문", "Entry door"),
        TEMP => tr(l, "실내 온도", "Room temperature"),
        _ => id,
    }
}
fn stamp(s: i64) -> String {
    fmt_iso_utc(1_797_156_000_000 + s * 1000)
}

pub fn files(problem: bool, l: Lang) -> Vec<(String, String)> {
    let auto = tr(l, "모션 감지 시 조명 켜기", "Motion lighting");
    let b = tr(l, "야간 소등", "Night lights off");
    let a = tr(l, "야간 모드 동기화", "Sync night mode");
    let mut yaml = format!(
        "
- id: motion_light
  alias: {auto}
  mode: single
  triggers: [{{trigger: state, entity_id: {MOTION}, to: 'on'}}]
  conditions: [{{condition: state, entity_id: {NIGHT}, state: 'off'}}]
  actions: [{{action: light.turn_on, target: {{entity_id: {LIGHT}}}}}]
- id: cooling
  alias: {}
  trigger: {{platform: numeric_state, entity_id: {TEMP}, above: 26}}
  action: {{service: switch.turn_on, entity_id: {FAN}}}
",
        tr(l, "침실 환기", "Cool bedroom")
    );
    if problem {
        yaml += &format!(
            "
- id: sync
  alias: {a}
  trigger: {{platform: state, entity_id: {LIGHT}}}
  action: {{service: input_boolean.toggle, data: {{entity_id: {NIGHT}}}}}
- id: lights_out
  alias: {b}
  trigger: {{platform: state, entity_id: {NIGHT}, to: 'on'}}
  action: {{service: light.turn_off, target: {{entity_id: {LIGHT}}}}}
"
        )
    }
    let mut log = vec![];
    let mut traces = vec![];
    let mut add = |s, id: &str, state: &str, cid: &str, parent: Option<&str>| {
        log.push(json!({"when":stamp(s),"entity_id":id,"state":state,"context_id":cid,"context_parent_id":parent,"context_user_id":if cid.starts_with("manual"){Some("demo-user-01")}else{None}}));
    };
    for (i, key) in [LIGHT, MOTION, NIGHT, FAN, DOOR, TEMP].iter().enumerate() {
        add(
            0,
            key,
            if i == 5 { "24 °C" } else { "off" },
            &format!("base{i}"),
            None,
        );
    }
    for (s, key, value, cid) in [
        (14, DOOR, "on", "entry"),
        (56, DOOR, "off", "close"),
        (88, TEMP, "26 °C", "warm"),
        (145, TEMP, "27 °C", "hot"),
        (148, FAN, "on", "cool"),
        (218, TEMP, "25 °C", "mild"),
        (263, FAN, "off", "manual-fan"),
        (300, TEMP, "24 °C", "end"),
    ] {
        add(s, key, value, cid, None);
    }
    let mut run = |s: i64,
                   id: &str,
                   cid: &str,
                   parent: &str,
                   trigger: &str,
                   service: &str,
                   target: &str,
                   execution: &str| {
        let mut steps =
            json!({"trigger/0":[{"changed_variables":{"trigger":{"description":trigger}}}]});
        if id == "motion_light" && execution != "failed_single" {
            steps["condition/0"] = json!([{"result":{"result":execution!="failed_conditions"}}]);
        }
        if execution == "finished" {
            steps["action/0"] = json!([{"result":{"params":{"domain":target.split('.').next(),"service":service,"target":{"entity_id":target}}}}]);
        }
        traces.push(json!({"trace":{"domain":"automation","item_id":id,"timestamp":{"start":stamp(s),"finish":stamp(s+2)},"context":{"id":cid,"parent_id":parent},"trigger":trigger,"trace":steps,"script_execution":execution}}))
    };
    run(
        146,
        "cooling",
        "cool",
        "hot",
        "sensor.room_temperature > 26",
        "turn_on",
        FAN,
        "finished",
    );
    let motion = tr(l, "복도 모션 센서 · 움직임 감지", "Hall motion · Detected");
    for s in if problem {
        vec![24, 116, 208]
    } else {
        vec![24]
    } {
        let sensor = format!("motion{s}");
        let on = format!("on{s}");
        add(s, MOTION, "on", &sensor, None);
        add(s + 2, LIGHT, "on", &on, Some(&sensor));
        add(s + 39, MOTION, "off", &format!("clear{s}"), None);
        run(
            s + 1,
            "motion_light",
            &on,
            &sensor,
            motion,
            "turn_on",
            LIGHT,
            "finished",
        );
        if problem {
            let sync = format!("sync{s}");
            let off = format!("off{s}");
            let reset = format!("reset{s}");
            add(s + 13, NIGHT, "on", &sync, Some(&on));
            add(s + 33, LIGHT, "off", &off, Some(&sync));
            add(s + 48, NIGHT, "off", &reset, Some(&off));
            run(
                s + 12,
                "sync",
                &sync,
                &on,
                "light.living_room → on",
                "toggle",
                NIGHT,
                "finished",
            );
            run(
                s + 32,
                "lights_out",
                &off,
                &sync,
                "input_boolean.night_mode → on",
                "turn_off",
                LIGHT,
                "finished",
            );
            run(
                s + 47,
                "sync",
                &reset,
                &off,
                "light.living_room → off",
                "toggle",
                NIGHT,
                "finished",
            );
        } else {
            add(243, LIGHT, "off", "manual-light", None)
        }
    }
    if problem {
        run(
            26,
            "motion_light",
            "busy",
            "motion24",
            motion,
            "",
            LIGHT,
            "failed_single",
        );
        add(68, MOTION, "on", "again", None);
        add(85, MOTION, "off", "quiet", None);
        run(
            69,
            "motion_light",
            "blocked",
            "again",
            motion,
            "",
            LIGHT,
            "failed_conditions",
        );
    }
    vec![
        ("automations.yaml".into(), yaml),
        ("traces.json".into(), Json::Array(traces).to_string()),
        ("logbook.json".into(), Json::Array(log).to_string()),
    ]
}
