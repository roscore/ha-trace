use super::*;
use crate::automation::matrix;
fn btn(key: &str, symbol: &str, name: &str) -> String {
    format!(
        "<button data-act='{key}' title='{name}' aria-label='{name}'>{}</button>",
        icon(symbol)
    )
}
fn level(s: Sev) -> &'static str {
    match s {
        Sev::Info => "info",
        Sev::Warn => "warn",
        Sev::Problem => "danger",
    }
}
impl App {
    pub(super) fn name(&self, id: &str) -> String {
        if self.sample.is_some() {
            samples::name(id, self.lang).into()
        } else {
            self.t
                .changes
                .iter()
                .find(|c| c.e.entity == id && !c.e.name.is_empty())
                .map_or_else(|| id.to_owned(), |c| c.e.name.clone())
        }
    }
    pub(super) fn error(&self, e: &ParseError) -> String {
        let l = self.lang;
        let pos = format!(
            "{} {}{}",
            tr(l, "줄", "Line"),
            e.line,
            e.col
                .map(|c| format!(", {} {c}", tr(l, "열", "column")))
                .unwrap_or_default()
        );
        let msg = if e.msg.is_empty() {
            tr(l, "지원하지 않거나 빈 파일", "Empty or unsupported file")
        } else {
            &e.msg
        };
        format!("{pos} · {msg}")
    }
    pub(super) fn header(&self) {
        let l = self.lang;
        let title = tr(
            l,
            "홈어시스턴트 “누가 켰지?” 추적기",
            "Home Assistant cause tracer",
        );
        doc().set_title(&format!("ha-trace · {title}"));
        let bad = tr(l, "싸움+루프 샘플", "Conflict + loop");
        let good = tr(l, "정상 샘플", "Healthy sample");
        let current = match self.sample {
            Some(true) => bad,
            Some(false) => good,
            _ => tr(l, "샘플", "Samples"),
        };
        let menu = if self.menu {
            format!("<div class=menu><button data-act=bad>{bad}</button><button data-act=good>{good}</button></div>")
        } else {
            String::new()
        };
        el("header").set_inner_html(&format!("<div class=logo>{}</div><strong>ha-trace</strong><span class=subtitle>{title}</span><div class=spacer></div>
     <div class=picker><button data-act=sample>{}<span>{current}</span>{}</button>{menu}</div>
     <button data-act=upload>{}{}</button><button data-act=lang>{}</button>",icon("pulse"),icon("sample"),icon("down"),icon("upload"),tr(l,"파일 추가","Add files"),tr(l,"EN","한국어")));
    }
    pub(super) fn render(&self) {
        let l = self.lang;
        let _ = doc()
            .document_element()
            .unwrap()
            .set_attribute("lang", l.code());
        self.header();
        el("drop").set_text_content(Some(tr(l, "여기에 파일을 놓으세요", "Drop files here")));
        let fs = &self.findings;
        let s = verdict(fs);
        let (mut reason, fix) = overview(
            fs,
            l,
            !self.t.autos.is_empty() || !self.t.runs.is_empty() || self.t.range().is_some(),
        );
        if self.sample.is_some() {
            reason = reason.replace(samples::LIGHT, samples::name(samples::LIGHT, l))
        }
        let mut stats = String::new();
        for (n, label) in [
            (self.t.lanes.len(), tr(l, "엔티티", "Entities")),
            (self.t.changes.len(), tr(l, "상태 변경", "Changes")),
            (self.t.runs.len(), tr(l, "실행 기록", "Runs")),
        ] {
            stats += &format!("<div><strong>{n}</strong><span>{label}</span></div>");
        }
        el("verdict").set_class_name(level(s));
        el("verdict").set_inner_html(&format!("<div class=badge>{}{}</div><div class=summary><b>{}</b><span><em>{}</em>{fix}</span></div><div class=stats>{stats}</div>",icon(if s==Sev::Info{"check"}else{"alert"}),status(s,l),esc(&reason),tr(l,"해결","Tip")));
        let mut chips = String::new();
        for (i, (name, f)) in self.files.iter().enumerate() {
            let (kind, class, title) = match f {
                Ok(p) => (p.kind(l).to_owned(), "", name.clone()),
                Err(e) => (
                    format!(
                        "{} {}{}",
                        tr(l, "오류 · 줄", "Error · line"),
                        e.line,
                        e.col
                            .map(|col| format!(", {} {col}", tr(l, "열", "col")))
                            .unwrap_or_default()
                    ),
                    "error",
                    self.error(e),
                ),
            };
            let label = format!(
                "{}<span>{}</span><small>{}</small>",
                icon("file"),
                esc(name),
                kind
            );
            let label = if f.is_err() {
                format!("<button data-act='error:{i}'>{label}</button>")
            } else {
                label
            };
            chips += &format!(
                "<div class='chip {class}' title='{}'>{label}{}</div>",
                esc(&title),
                btn(&format!("remove:{i}"), "close", tr(l, "제거", "Remove"))
            );
        }
        el("files").set_inner_html(&format!(
            "<div class=chips>{chips}</div><span>{}{}</span>",
            icon("lock"),
            tr(l, "브라우저에서만 분석", "Processed locally")
        ));
        let range = self
            .t
            .range()
            .map(|(a, b)| {
                let date = |x| time::fmt_date(x, offset(x));
                let end = if date(a) == date(b) {
                    clock(b)
                } else {
                    time::fmt_datetime(b, offset(b))
                };
                format!("{} &nbsp; {} – {end}", date(a), clock(a))
            })
            .unwrap_or_default();
        el("tools").set_inner_html(&format!(
            "<h2>{}{}</h2><span>{range}</span><div class=controls>{}{}{}</div>",
            icon("chart"),
            tr(l, "타임라인", "Timeline"),
            btn("out", "minus", tr(l, "축소", "Zoom out")),
            btn("in", "plus", tr(l, "확대", "Zoom in")),
            btn("fit", "fit", tr(l, "전체 보기", "Fit all"))
        ));
        el("legend").set_inner_html(&format!(
            "<i></i>{}<i></i>{}<i></i>{}<span>{}</span>",
            tr(l, "켜짐", "On"),
            tr(l, "꺼짐", "Off"),
            tr(l, "충돌", "Conflict"),
            tr(
                l,
                "휠로 확대 · 드래그로 이동",
                "Wheel to zoom · Drag to pan"
            )
        ));
        if self.t.lanes.is_empty() {
            el("legend").set_inner_html(if self.t.run_lanes.is_empty() {
                tr(
                    l,
                    "로그북이나 기록 JSON이 필요합니다.",
                    "Logbook or history JSON required.",
                )
            } else {
                tr(
                    l,
                    "실행 시작 시각 · 점을 선택하면 추적 기록을 볼 수 있습니다.",
                    "Run start times · Select a marker for trace details.",
                )
            });
        }
        self.panel();
        self.draw()
    }
    pub(super) fn panel(&self) {
        let l = self.lang;
        let _ = el("handle").set_attribute(
            "aria-label",
            tr(l, "패널 접기 또는 펼치기", "Collapse or expand panel"),
        );
        let mut tabs = String::new();
        for (i, (sym, name)) in [
            ("cause", tr(l, "원인 사슬", "Cause")),
            ("list", tr(l, "문제", "Issues")),
            ("matrix", tr(l, "매트릭스", "Matrix")),
            ("settings", tr(l, "설정", "Settings")),
            ("export", tr(l, "내보내기", "Export")),
        ]
        .iter()
        .enumerate()
        {
            let count = if i == 1 && !self.findings.is_empty() {
                format!("<sup>{}</sup>", self.findings.len())
            } else {
                String::new()
            };
            tabs += &format!(
                "<button class='{}' data-act='tab:{i}'>{}<span>{name}{count}</span></button>",
                if i == self.tab { "active" } else { "" },
                icon(sym)
            )
        }
        el("tabs").set_inner_html(&tabs);
        let body = match self.tab {
            0 => self.cause(),
            1 => self.issues(),
            2 => self.matrix(),
            3 => self.settings(),
            _ => self.export(),
        };
        el("content").set_inner_html(&body);
        el("content").set_scroll_top(0);
    }
    fn cause(&self) -> String {
        let l = self.lang;
        let mut html = String::new();
        if let Some(i) = self.selected {
            let c = &self.t.changes[i];
            let state = c.e.state.as_deref().unwrap_or("");
            html+=&format!("<div class=selected><h2>{}{}<time>{}</time></h2><div class=change><code>{}</code><span>{}</span>{}<b>{}</b></div></div>",
        icon(if c.e.entity.starts_with("light."){"bulb"}else{"power"}),esc(&self.name(&c.e.entity)),clock(c.e.at),esc(&c.e.entity),esc(c.prev.as_deref().unwrap_or("—")),icon("arrow"),esc(state));
            if self.run.is_none() {
                html += &format!(
                    "<h3>{}</h3><p>{}</p>",
                    tr(l, "변경 원인", "Cause"),
                    esc(&self.t.label(&c.cause, l))
                );
            }
        }
        if let Some(j) = self.run {
            let r = &self.t.runs[j];
            let kind = if r.script {
                tr(l, "스크립트", "Script")
            } else {
                tr(l, "자동화", "Automation")
            };
            let id = if r.id.is_empty() { "—" } else { &r.id };
            let name = if r.alias.is_empty() {
                tr(l, "알 수 없음", "Unknown")
            } else {
                &r.alias
            };
            html += &format!(
                "<div class=source>{}<div><small>{kind} · {}</small><b>{}</b></div></div>",
                icon("auto"),
                esc(id),
                esc(name)
            );
            if self.selected.is_none() {
                html += &format!(
                    "<p>{} · {}</p>",
                    r.start.map(clock).unwrap_or_default(),
                    esc(&r.execution)
                )
            }
            let step = |symbol: &str, title: &str, text: &str, path: &str, pass: Option<bool>| {
                let badge = match pass {
                    Some(true) => format!("<em>{}</em>", tr(l, "통과", "Passed")),
                    Some(false) => format!("<em class=failed>{}</em>", tr(l, "실패", "Failed")),
                    None => String::new(),
                };
                let path = if path.is_empty() {
                    String::new()
                } else {
                    format!("<code>{}</code>", esc(path))
                };
                format!("<div class='step {symbol}'><i>{}</i><div><b>{title}</b>{badge}{path}<p>{}</p></div></div>",icon(symbol),esc(text))
            };
            html += "<div class=chain>";
            html += &step(
                "trigger",
                tr(l, "트리거", "Trigger"),
                if r.trigger.is_empty() {
                    tr(l, "알 수 없음", "Unknown")
                } else {
                    &r.trigger
                },
                "",
                None,
            );
            for s in &r.steps {
                let (sym, title) = if s.condition {
                    ("condition", tr(l, "조건", "Condition"))
                } else {
                    ("action", tr(l, "동작", "Action"))
                };
                html += &step(
                    sym,
                    title,
                    if s.text.is_empty() {
                        tr(l, "알 수 없음", "Unknown")
                    } else {
                        &s.text
                    },
                    &s.path,
                    s.pass,
                );
            }
            html += "</div>";
            if !r.traced {
                html += &format!(
                    "<p>{}</p>",
                    tr(
                        l,
                        "단계별 기록을 보려면 추적 JSON을 추가하세요.",
                        "Add trace JSON for step details."
                    )
                )
            }
            if let Some(p) = self.t.parents[j] {
                html += &format!(
                    "<button data-act='run:{p}'>{} · {}</button>",
                    tr(l, "이전 실행", "Parent run"),
                    esc(&self.t.runs[p].alias)
                )
            }
        }
        if html.is_empty() {
            html += &format!(
                "<h2>{}</h2><p>{}</p>",
                tr(l, "변경 원인 추적", "Trace a change"),
                tr(
                    l,
                    "타임라인의 점을 선택하면 실행 과정을 볼 수 있습니다.",
                    "Select a timeline marker to inspect its cause."
                )
            );
            if !self.findings.is_empty() {
                html += &format!(
                    "<button class=wide data-act='tab:1'>{} {} {}</button>",
                    tr(l, "문제 목록", "View findings"),
                    self.findings.len(),
                    icon("arrow")
                )
            }
            if !self.t.changes.is_empty() {
                html += &format!("<h3>{}</h3>", tr(l, "최근 상태 변경", "Recent changes"))
            }
            for (i, c) in self.t.changes.iter().enumerate().rev().take(30) {
                html += &format!(
                    "<button class=row data-act='select:{i}'><time>{}</time>{}<b>{}</b></button>",
                    clock(c.e.at),
                    esc(&self.name(&c.e.entity)),
                    esc(c.e.state.as_deref().unwrap_or(""))
                )
            }
        }
        if self.t.changes.is_empty() && !self.t.runs.is_empty() {
            html += &format!("<h3>{}</h3>", tr(l, "실행 기록", "Runs"));
            for (i, r) in self.t.runs.iter().enumerate() {
                html += &format!(
                    "<button class=row data-act='run:{i}'>{} {}</button>",
                    r.start.map(clock).unwrap_or_default(),
                    esc(&r.alias)
                )
            }
        }
        html
    }
    fn issues(&self) -> String {
        let l = self.lang;
        let mut html = format!(
            "<h2>{} · {}</h2>",
            tr(l, "문제 목록", "Findings"),
            self.findings.len()
        );
        if self.findings.is_empty() {
            html += &format!(
                "<p>{}</p>",
                tr(l, "발견된 항목이 없습니다.", "No findings.")
            )
        }
        for (i, f) in self.findings.iter().enumerate() {
            let detail = if let Some((a, b)) = &f.pair {
                format!("{} · {a} ↔ {b}", self.name(&f.detail))
            } else if f.kind == Kind::Frequent {
                let minutes = self.settings.minutes;
                let window = tr(l, &format!("{minutes}분"), &format!("{minutes} min")).to_owned();
                format!("{} / {window}", f.reason(l))
            } else {
                f.detail.clone()
            };
            let label = if f.sev == Sev::Info {
                tr(l, "정보", "Info")
            } else {
                status(f.sev, l)
            };
            html+=&format!("<button class='finding {}' data-act='focus:{i}'><b><em>{label}</em>{}{}</b><span>{}</span><small>{}</small></button>",level(f.sev),f.title(l),icon("arrow"),esc(&detail),f.fix(l))
        }
        html
    }
    fn matrix(&self) -> String {
        let l = self.lang;
        let mut html = format!("<h2>{}</h2>", tr(l, "자동화 매트릭스", "Automation matrix"));
        if self.t.autos.is_empty() {
            return html
                + tr(
                    l,
                    "<p>자동화 YAML 파일을 추가하세요.</p>",
                    "<p>Add an automation YAML file.</p>",
                );
        }
        html+=&format!("<p class=keys><b>R</b> {} <b>W</b> {} <b>RW</b> {}</p><div class=table><table><thead><tr><th>{}</th>",tr(l,"읽기","Read"),tr(l,"쓰기","Write"),tr(l,"둘 다","Both"),tr(l,"엔티티","Entity"));
        for i in 1..=self.t.autos.len() {
            html += &format!("<th>{i}</th>")
        }
        html += "</tr></thead><tbody>";
        for (id, row) in matrix(&self.t.autos) {
            html += &format!("<tr><td title='{}'>{}</td>", esc(&id), esc(&self.name(&id)));
            for value in row {
                html += match value {
                    (true, true) => "<td><b>RW</b></td>",
                    (true, false) => "<td><b>R</b></td>",
                    (false, true) => "<td><b class=w>W</b></td>",
                    _ => "<td>·</td>",
                }
            }
            html += "</tr>"
        }
        html += "</tbody></table></div><div class=keylist>";
        for (i, a) in self.t.autos.iter().enumerate() {
            html += &format!("<div class=key><em>{}</em>{}</div>", i + 1, esc(&a.alias))
        }
        html + "</div>"
    }
    fn settings(&self) -> String {
        let l = self.lang;
        let mut html = format!("<h2>{}</h2>", tr(l, "감지 기준", "Detection thresholds"));
        for (id, name, v) in [
            (
                "seconds",
                tr(l, "충돌 간격 (초)", "Conflict window (sec)"),
                self.settings.seconds,
            ),
            (
                "count",
                tr(l, "잦은 실행 횟수", "Run count"),
                self.settings.count,
            ),
            (
                "minutes",
                tr(l, "실행 집계 구간 (분)", "Run window (min)"),
                self.settings.minutes,
            ),
        ] {
            html += &format!(
                "<label>{name}<input type=number id={id} min=1 max=99999 value={v}></label>"
            )
        }
        html += &format!(
            "<p>{}</p>",
            tr(
                l,
                "충돌이 2회 이상이거나 실행 횟수가 기준의 3배 이상이면 문제로 표시합니다.",
                "Two conflicts or three times the run threshold indicate a problem."
            )
        );
        html
    }
    fn export(&self) -> String {
        let l = self.lang;
        format!("<h2>{}</h2><div class=buttons><button data-act=copy>{}{}</button><button data-act=save>{}{}</button></div><pre>{}</pre>",tr(l,"내보내기","Export"),icon("copy"),tr(l,"보고서 복사","Copy report"),icon("export"),tr(l,"CSV 저장","Save CSV"),esc(&report::plain(&self.t,&self.findings,l,offset)))
    }
}
