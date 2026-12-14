use crate::{detect::*, report, samples, time, timeline::*, types::*, yamlio::ParseError};
use std::cell::RefCell;
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::*;
mod chart;
mod icons;
mod render;
use icons::icon;

fn win() -> Window {
    web_sys::window().unwrap()
}
fn doc() -> Document {
    win().document().unwrap()
}
fn el(id: &str) -> HtmlElement {
    doc().get_element_by_id(id).unwrap().unchecked_into()
}
fn offset(ms: i64) -> i32 {
    -(js_sys::Date::new(&JsValue::from_f64(ms as f64)).get_timezone_offset() as i32)
}
fn clock(ms: i64) -> String {
    time::fmt_clock(ms, offset(ms), false)
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
#[derive(Default)]
struct App {
    lang: Lang,
    sample: Option<bool>,
    files: Vec<(String, Result<Input, ParseError>)>,
    t: Timeline,
    settings: Settings,
    findings: Vec<Finding>,
    tab: usize,
    selected: Option<usize>,
    run: Option<usize>,
    menu: bool,
    view: chart::View,
    sheet: f64,
    handle: Option<(i32, f64)>,
    dragged: bool,
}
thread_local! {static APP:RefCell<App>=RefCell::new(App::default());}
fn update(f: impl FnOnce(&mut App)) {
    APP.with(|a| f(&mut a.borrow_mut()))
}

impl App {
    fn load(&mut self, problem: bool) {
        self.sample = Some(problem);
        self.files = samples::files(problem, self.lang)
            .into_iter()
            .map(|(n, s)| (n, Input::parse(&s)))
            .collect();
        self.analyze();
        if problem {
            self.tab = 1
        }
    }
    fn analyze(&mut self) {
        self.t = Timeline::merge(self.files.iter().filter_map(|(_, f)| f.as_ref().ok()));
        self.findings = detect(&self.t, self.settings);
        self.tab = if self.t.changes.is_empty() && !self.t.autos.is_empty() {
            2
        } else {
            0
        };
        self.selected = None;
        self.run = if self.t.changes.is_empty() && !self.t.runs.is_empty() {
            Some(0)
        } else {
            None
        };
        self.reset();
    }
    fn reset(&mut self) {
        self.view = chart::View::new(self.t.range())
    }
    fn choose(&mut self, i: usize) {
        self.selected = Some(i);
        self.run = if let Cause::Run(j) = self.t.changes[i].cause {
            Some(j)
        } else {
            None
        };
        self.tab = 0;
        if el("panel").client_height() < 215 {
            self.set_sheet(310.)
        }
    }
    fn focus(&mut self, n: usize) {
        let f = &self.findings[n];
        let run = f.run;
        let change = f.change.or_else(|| {
            run.and_then(|j| self.t.changes.iter().position(|c| c.cause == Cause::Run(j)))
        });
        self.selected = None;
        self.run = run;
        self.tab = 0;
        if let Some(i) = change {
            self.choose(i)
        }
        if let Some(at) = change
            .map(|i| self.t.changes[i].e.at)
            .or_else(|| run.and_then(|i| self.t.runs[i].start))
        {
            self.view.center = at as f64;
            self.view.span = self.view.span.min(150000.);
            if let Some(i) = change {
                self.reveal(i)
            } else if let Some(j) = run {
                if !self.t.run_lanes.is_empty() {
                    self.reveal_row(&self.t.runs[j].id.clone())
                }
            }
        } else if run.is_none() {
            self.tab = 2
        }
    }
    fn set_sheet(&mut self, h: f64) {
        let max = el("panel").parent_element().unwrap().client_height() as f64 - 95.;
        self.sheet = h.clamp(72., max.max(72.));
        let _ = el("panel")
            .style()
            .set_property("--sheet", &format!("{}px", self.sheet));
    }
    fn act(&mut self, action: &str) {
        let (key, index) = action.split_once(':').unwrap_or((action, ""));
        let i = index.parse::<usize>().unwrap_or_default();
        self.menu = key == "sample" && !self.menu;
        match key {
            "bad" => self.load(true),
            "good" => self.load(false),
            "lang" => {
                self.lang = self.lang.flip();
                if let Some(p) = self.sample {
                    let (tab, sel, run, view) = (
                        self.tab,
                        self.selected,
                        self.run,
                        std::mem::take(&mut self.view),
                    );
                    let keep: Vec<_> = self.files.iter().map(|(n, _)| n.clone()).collect();
                    self.load(p);
                    self.files.retain(|(name, _)| keep.contains(name));
                    self.analyze();
                    self.tab = tab;
                    self.selected = sel;
                    self.run = run;
                    self.view = view;
                }
            }
            "remove" => {
                let _ = self.files.remove(i);
                self.analyze()
            }
            "upload" => el("picker").click(),
            "tab" => {
                self.tab = i;
                if el("panel").client_height() < 215 {
                    self.set_sheet(360.)
                }
            }
            "focus" => self.focus(i),
            "run" => {
                self.selected = None;
                self.run = Some(i);
                self.tab = 0;
                if !self.t.run_lanes.is_empty() {
                    self.reveal_row(&self.t.runs[i].id.clone())
                }
                if let Some(at) = self.t.runs[i].start {
                    self.view.center = at as f64
                }
            }
            "select" => {
                self.choose(i);
                self.view.center = self.t.changes[i].e.at as f64;
                self.reveal(i)
            }
            "in" => self.view.zoom(0.65, 0.),
            "out" => self.view.zoom(1.55, 0.),
            "fit" => self.reset(),
            "copy" => copy(
                report::plain(&self.t, &self.findings, self.lang, offset),
                self.lang,
            ),
            "save" => download(&report::csv(&self.t, &self.findings, self.lang)),
            "collapse" => {
                if !self.dragged {
                    self.set_sheet(if el("panel").client_height() > 180 {
                        72.
                    } else {
                        360.
                    })
                }
                self.dragged = false;
            }
            "error" => {
                if let Err(e) = &self.files[i].1 {
                    toast(&self.error(e))
                }
            }
            _ => {}
        }
        self.render()
    }
}
fn toast(text: &str) {
    let t = el("toast");
    t.set_text_content(Some(text));
    t.set_hidden(false);
    let done = Closure::once_into_js(|| el("toast").set_hidden(true));
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(done.unchecked_ref(), 3500);
}
fn copy(text: String, l: Lang) {
    let clipboard = win().navigator().clipboard();
    if clipboard.is_undefined() {
        toast(tr(
            l,
            "클립보드를 사용할 수 없습니다.",
            "Clipboard unavailable.",
        ));
        return;
    }
    let promise = clipboard.write_text(&text);
    spawn_local(async move {
        if JsFuture::from(promise).await.is_ok() {
            toast(tr(l, "보고서를 복사했습니다.", "Report copied."))
        } else {
            toast(tr(
                l,
                "복사 권한을 확인하세요.",
                "Check clipboard permission.",
            ))
        }
    })
}
fn download(s: &str) {
    let parts = js_sys::Array::of1(&JsValue::from_str(s));
    let opts = BlobPropertyBag::new();
    opts.set_type("text/csv;charset=utf-8");
    if let Ok(blob) = Blob::new_with_str_sequence_and_options(&parts, &opts) {
        if let Ok(url) = Url::create_object_url_with_blob(&blob) {
            let a: HtmlAnchorElement = doc().create_element("a").unwrap().unchecked_into();
            a.set_href(&url);
            a.set_download("ha-trace.csv");
            a.click();
            let cb = Closure::once_into_js(move || {
                let _ = Url::revoke_object_url(&url);
            });
            let _ = win()
                .set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 1000);
        }
    }
}
fn import(list: FileList) {
    let files: Vec<_> = (0..list.length()).filter_map(|i| list.item(i)).collect();
    if files.is_empty() {
        return;
    }
    spawn_local(async move {
        let mut batch = vec![];
        for file in files {
            let s = JsFuture::from(file.text())
                .await
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_default();
            batch.push((file.name(), Input::parse(&s)));
        }
        update(|a| {
            if a.sample.take().is_some() {
                a.files.clear()
            }
            a.files.extend(batch);
            a.analyze();
            a.render()
        })
    })
}
fn listen<T: JsCast + wasm_bindgen::convert::FromWasmAbi + 'static>(
    target: &EventTarget,
    name: &str,
    f: impl FnMut(T) + 'static,
) {
    let cb = Closure::<dyn FnMut(T)>::new(f);
    target
        .add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())
        .unwrap();
    cb.forget()
}
pub fn start() {
    update(|a| {
        a.load(true);
        a.render()
    });
    // The header button opens the native picker. Keep its synthetic click
    // from recursively invoking the delegated handler below.
    listen(&el("picker"), "click", |e: Event| e.stop_propagation());
    listen(&doc(), "click", |e: Event| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let action = target
            .closest("[data-act]")
            .ok()
            .flatten()
            .and_then(|el| el.get_attribute("data-act"));
        if let Some(act) = action {
            update(|a| a.act(&act))
        } else if target.closest("header").ok().flatten().is_none() {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut() {
                    if a.menu {
                        a.menu = false;
                        a.header()
                    }
                }
            })
        }
    });
    listen(&doc(), "change", |e: Event| {
        let Some(input) = e
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        if input.id() == "picker" {
            if let Some(list) = input.files() {
                import(list)
            }
            input.set_value("");
            return;
        }
        update(|a| {
            let v = input.value().parse::<usize>().unwrap_or(1).clamp(1, 99999);
            match input.id().as_str() {
                "seconds" => a.settings.seconds = v,
                "minutes" => a.settings.minutes = v,
                "count" => a.settings.count = v,
                _ => return,
            }
            a.findings = detect(&a.t, a.settings);
            a.render()
        })
    });
    listen(&doc(), "dragover", |e: DragEvent| {
        e.prevent_default();
        el("drop").set_hidden(false)
    });
    listen(&doc(), "dragleave", |e: DragEvent| {
        if e.related_target().is_none() {
            el("drop").set_hidden(true)
        }
    });
    listen(&doc(), "drop", |e: DragEvent| {
        e.prevent_default();
        el("drop").set_hidden(true);
        if let Some(list) = e.data_transfer().and_then(|d| d.files()) {
            import(list)
        }
    });
    listen(&el("handle"), "pointerdown", |e: PointerEvent| {
        let _ = el("handle").set_pointer_capture(e.pointer_id());
        update(|a| {
            a.handle = Some((e.client_y(), el("panel").client_height() as f64));
            a.dragged = false;
        })
    });
    listen(&el("handle"), "pointermove", |e: PointerEvent| {
        update(|a| {
            if let Some((y, h)) = a.handle {
                if (y - e.client_y()).abs() > 3 {
                    a.dragged = true;
                    a.set_sheet(h + (y - e.client_y()) as f64)
                }
            }
        })
    });
    for name in ["pointerup", "pointercancel"] {
        listen(&el("handle"), name, |_: Event| update(|a| a.handle = None))
    }
    chart::init()
}
