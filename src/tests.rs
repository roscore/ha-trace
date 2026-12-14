use crate::{automation::matrix, detect::*, report, samples, timeline::*, types::*};
use serde_json::json;

#[test]
fn child_context_with_parent_name_is_not_a_second_run() {
    let p=Input::parse(r#"[
        {"when":1,"entity_id":"automation.a","context_id":"a"},
        {"when":2,"entity_id":"light.x","state":"on","context_entity_id":"automation.a","context_id":"b","context_parent_id":"a"}
    ]"#).unwrap();
    let t = Timeline::merge([&p]);
    assert_eq!(t.runs.len(), 1);
    assert_eq!(t.changes[0].cause, Cause::Run(0));
    assert!(findings(&t).is_empty());
}

fn sample(problem: bool) -> Timeline {
    let inputs: Vec<_> = samples::files(problem, Lang::Ko)
        .iter()
        .map(|(_, s)| Input::parse(s).unwrap())
        .collect();
    Timeline::merge(&inputs)
}
fn findings(t: &Timeline) -> Vec<Finding> {
    detect(t, Settings::default())
}

#[test]
fn sample_verdicts() {
    let t = sample(true);
    let fs = findings(&t);
    assert_eq!(verdict(&fs), Sev::Problem);
    assert_eq!(fs.iter().filter(|f| f.kind == Kind::Fight).count(), 1);
    assert_eq!(fs.iter().find(|f| f.kind == Kind::Fight).unwrap().count, 3);
    assert!(fs.iter().any(|f| f.kind == Kind::Single));
    assert_eq!(verdict(&findings(&sample(false))), Sev::Info);
}
#[test]
fn static_and_observed_cycles() {
    let mut t = sample(true);
    assert!(findings(&t)
        .iter()
        .any(|f| f.kind == Kind::Loop && f.sev == Sev::Problem));
    t.parents.fill(None);
    assert!(findings(&t)
        .iter()
        .any(|f| f.kind == Kind::Loop && f.sev == Sev::Warn));
}
#[test]
fn blocked_path_and_summary() {
    let t = sample(true);
    let fs = findings(&t);
    let f = fs.iter().find(|f| f.kind == Kind::Blocked).unwrap();
    assert!(f.detail.contains("condition/0") && f.detail.contains("night_mode"));
    assert_eq!(f.sev, Sev::Info);
}
fn fight(other: &str, delay: i64) -> Timeline {
    let input=Input::parse(&json!([
  {"when":1,"entity_id":"light.x","state":"on","context_entity_id":"automation.a","context_id":"x"},
  {"when":1+delay,"entity_id":other,"state":"off","context_entity_id":"automation.b","context_id":"y"}
 ]).to_string()).unwrap();
    Timeline::merge([&input])
}
#[test]
fn one_fight_is_warning() {
    assert_eq!(verdict(&findings(&fight("light.x", 60))), Sev::Warn);
    assert!(detect(
        &fight("light.x", 5),
        Settings {
            seconds: 4,
            ..Default::default()
        }
    )
    .is_empty());
}
#[test]
fn distant_or_different_changes_are_safe() {
    assert!(findings(&fight("light.x", 61)).is_empty());
    assert!(findings(&fight("light.y", 1)).is_empty());
}
#[test]
fn runs_window_and_overlaps() {
    let traces:Vec<_>=(0..30).map(|i|json!({"item_id":"alarm","config":{"mode":"single"},"timestamp":{"start":i,"finish":i+2},"trace":{}})).collect();
    let p = Input::parse(&json!(traces).to_string()).unwrap();
    let t = Timeline::merge([&p]);
    let fs = findings(&t);
    assert!(fs.iter().any(|f| f.kind == Kind::Single));
    assert!(fs
        .iter()
        .any(|f| f.kind == Kind::Frequent && f.sev == Sev::Problem));
    assert_eq!(
        verdict(&detect(
            &t,
            Settings {
                count: 15,
                ..Settings::default()
            }
        )),
        Sev::Warn
    );
}
#[test]
fn contexts_link_across_files() {
    let a = Input::parse(r#"[{"entity_id":"automation.demo","when":1,"context_id":"a"}]"#).unwrap();
    let h=Input::parse(r#"[[{"entity_id":"light.test","state":"on","last_changed":2,"context":{"id":"b","parent_id":"a"}},
 {"entity_id":"light.test","state":"off","last_changed":3,"context":{"user_id":"abcdefghijk"}},
 {"entity_id":"light.test","state":"on","last_changed":4}]]"#).unwrap();
    let t = Timeline::merge([&h, &a]);
    assert_eq!(t.changes[0].cause, Cause::Run(0));
    assert_eq!(t.changes[1].cause, Cause::User("abcdefgh".into()));
    assert_eq!(t.changes[2].cause, Cause::Unknown);
}
#[test]
fn matrix_nested_and_targets() {
    let p=Input::parse("triggers: [{trigger: state, entity_id: switch.s}]\ncondition: {condition: state, entity_id: light.x}\nactions:\n - choose:\n   - sequence: [{action: script.demo}, {scene: scene.demo}, {service: light.turn_on, data: {entity_id: light.x}, target: {area_id: room, device_id: bulb}}]").unwrap();
    let m = matrix(&p.autos);
    assert_eq!(m["light.x"][0], (true, true));
    assert_eq!(m["switch.s"][0], (true, false));
    for k in ["script.demo", "scene.demo", "device:bulb", "area:room"] {
        assert_eq!(m[k][0], (false, true))
    }
}
#[test]
fn escaping_and_reports() {
    assert_eq!(report::cell("a,\"b\nc"), "\"a,\"\"b\nc\"");
    assert_eq!(report::cell("=2"), "\"'=2\"");
    let t = sample(true);
    let fs = findings(&t);
    assert!(report::csv(&t, &fs, Lang::En).contains("on/off conflicts"));
    assert!(report::plain(&t, &fs, Lang::Ko, |_| 0).contains("문제"));
}
#[test]
fn empty_and_unsupported() {
    for s in [
        "",
        " \n",
        "null",
        "no",
        "[]",
        "{{{{",
        "[1,",
        "\u{0}",
        "한글",
        "{\"trace\":false}",
    ] {
        assert!(Input::parse(s).is_err())
    }
}
#[test]
fn trace_step_evidence() {
    let p=Input::parse(r#"{"trace":{"item_id":"a","context":{"id":"r"},"trace":{"trigger/0":[{"changed_variables":{"trigger":{"description":"Motion","to_state":{"entity_id":"binary_sensor.x","state":"on","last_changed":1,"context":{"id":"trigger"}}}}}],"action/0":[{"result":{"params":{"domain":"light","service":"turn_on","service_data":{"entity_id":"light.x"}}}}]}}}"#).unwrap();
    assert_eq!(p.runs[0].trigger, "Motion");
    assert_eq!(p.runs[0].ctx.parent.as_deref(), Some("trigger"));
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.runs[0].steps[0].text, "light.turn_on → light.x");
}
#[test]
fn duplicate_history_retains_cause() {
    let log=Input::parse(r#"[{"entity_id":"light.x","state":"on","when":2,"context_id":"a","context_entity_id":"automation.x"}]"#).unwrap();
    let snapshot =
        Input::parse(r#"[{"entity_id":"light.x","state":"on","last_changed":2}]"#).unwrap();
    for inputs in [[&snapshot, &log], [&log, &snapshot]] {
        let t = Timeline::merge(inputs);
        assert_eq!(t.changes.len(), 1);
        assert_eq!(t.changes[0].cause, Cause::Run(0))
    }
}
#[test]
fn service_scene_script_causes() {
    let p=Input::parse(r#"[
 {"when":1,"entity_id":"light.x","state":"on","context_entity_id":"script.evening"},
 {"when":2,"entity_id":"light.x","state":"off","context_entity_id":"scene.dim"},
 {"when":3,"entity_id":"light.x","state":"on","context_entity_id":"switch.a","context_domain":"light","context_service":"turn_on"}
 ]"#).unwrap();
    let t = Timeline::merge([&p]);
    for (c, expected) in
        t.changes
            .iter()
            .zip(["Script", "Scene", "Service · switch.a light.turn_on"])
    {
        assert!(t.label(&c.cause, Lang::En).starts_with(expected));
    }
}
#[test]
fn repeated_blocks_are_warnings() {
    let trace = json!({"trace":{"item_id":"test","last_step":"condition/1","script_execution":"failed_conditions","config":{"conditions":[{},{"alias":"Daytime"}]},"trace":{"condition/1":[{}]}}});
    let p = Input::parse(&json!([trace, trace, trace]).to_string()).unwrap();
    let t = Timeline::merge([&p]);
    assert_eq!(t.runs[0].steps.len(), 1);
    let fs = findings(&t);
    assert_eq!(fs.len(), 3);
    assert!(fs
        .iter()
        .all(|f| f.sev == Sev::Warn && f.detail.contains("Daytime")))
}
#[test]
fn successful_branch_is_not_blocked() {
    let p=Input::parse(r#"{"trace":{"condition/0":[{"result":{"result":true}}],"condition/0/conditions/0":[{"result":{"result":false}}],"action/0":[{}]},"script_execution":"finished"}"#).unwrap();
    assert!(findings(&Timeline::merge([&p])).is_empty())
}
#[test]
fn logbook_only_parent_cycle() {
    let p = Input::parse(
        r#"[
 {"when":1,"entity_id":"automation.first","context_id":"a"},
 {"when":2,"entity_id":"automation.second","context_id":"b","context_parent_id":"a"},
 {"when":3,"entity_id":"automation.first","context_id":"c","context_parent_id":"b"}
 ]"#,
    )
    .unwrap();
    assert_eq!(verdict(&findings(&Timeline::merge([&p]))), Sev::Problem)
}
#[test]
fn bad_json_does_not_fall_back_to_history_yaml() {
    let err = Input::parse("[\n  {\"state\": \"off\",\n \"when\": }]").unwrap_err();
    assert_eq!(err.line, 3)
}
