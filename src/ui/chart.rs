use super::*;
use std::collections::BTreeMap;
use std::f64::consts::TAU;
type Paint = CanvasRenderingContext2d;
const AXIS: f64 = 35.;
const COLORS: [&str; 6] = [
    "#ffce69", "#50daca", "#ae97ff", "#67afff", "#f395b9", "#ff9a68",
];
const GLYPHS:[&str;6]=[
 "M9 18v-2a7 7 0 1 1 6 0v2zM10 21h4",
 "M14 4a2 2 0 1 1 4 0 2 2 0 1 1-4 0M5 12l3-4 5-1 3 5h4M12 8l-2 6 5 3v5M10 14l-3 5-4 1",
 "M20 15A9 9 0 0 1 9 4a9 9 0 1 0 11 11z",
 "M10 10C3 3 18 0 14 9L13 10M14 11C24 4 24 20 15 14L14 13M13 14C20 23 5 23 10 15L11 14M10 13C0 20 0 5 9 10L10 11M14 12a2 2 0 1 0-4 0 2 2 0 1 0 4 0",
 "M3 21h18M6 21V4l10-2v19m0-16h3v16M12 12v1",
 "M9 14V5a3 3 0 0 1 6 0v9a5 5 0 1 1-6 0M12 9v9"
];
#[derive(Default)]
pub(super) struct View {
    pub center: f64,
    pub span: f64,
    full: f64,
    scroll: f64,
    points: BTreeMap<i32, (f64, f64)>,
    start: Option<(f64, f64)>,
    hover: Option<usize>,
}
impl View {
    pub fn new(range: Option<(i64, i64)>) -> Self {
        let (a, b) = range.unwrap_or_default();
        let full = ((b - a) as f64).max(10000.) * 1.08;
        Self {
            center: (a + b) as f64 / 2.,
            span: full,
            full,
            ..Default::default()
        }
    }
    pub fn zoom(&mut self, f: f64, p: f64) {
        let span = (self.span * f).clamp(500., self.full * 2.);
        self.center += (self.span - span) * p;
        self.span = span;
    }
}
struct Layout {
    w: f64,
    h: f64,
    left: f64,
    row: f64,
    small: bool,
}
impl Layout {
    fn new(n: usize) -> Self {
        let w = el("plot").client_width() as f64;
        let h = el("plot").client_height() as f64;
        let small = w < 580.;
        Self {
            w,
            h,
            left: if small { w.min(360.) * 0.315 } else { 196. },
            row: ((h - AXIS) / n.max(1) as f64).max(if small { 35. } else { 50. }),
            small,
        }
    }
    fn dx(&self) -> f64 {
        (self.w - self.left).max(1.)
    }
    fn pos(&self, v: &View, at: i64) -> f64 {
        self.left + self.dx() * (0.5 + (at as f64 - v.center) / v.span)
    }
    fn scroll_max(&self, n: usize) -> f64 {
        (AXIS + n as f64 * self.row - self.h).max(0.)
    }
}
fn line(c: &Paint, color: &str, x: f64, y: f64, x2: f64, y2: f64, width: f64) {
    c.begin_path();
    c.set_stroke_style_str(color);
    c.set_line_width(width);
    c.move_to(x, y);
    c.line_to(x2, y2);
    c.stroke();
}
fn dot(c: &Paint, color: &str, x: f64, y: f64, r: f64) {
    c.set_fill_style_str(color);
    c.begin_path();
    let _ = c.arc(x, y, r, 0., TAU);
    c.fill()
}
fn label(c: &Paint, text: &str, x: f64, y: f64, color: &str, font: &str) {
    c.set_font(font);
    c.set_fill_style_str(color);
    let _ = c.fill_text(text, x, y);
}
fn tick(span: f64, w: f64) -> f64 {
    let aim = span / (w / 95.).max(2.);
    [
        100., 200., 500., 1000., 2000., 5000., 10000., 15000., 30000., 60000., 120000., 300000.,
        600000., 900000., 1800000., 3600000., 7200000., 10800000., 21600000., 43200000., 86400000.,
    ]
    .into_iter()
    .find(|x| *x >= aim)
    .unwrap_or_else(|| (aim / 86400000.).ceil() * 86400000.)
}
impl App {
    pub(super) fn reveal(&mut self, i: usize) {
        self.reveal_row(&self.t.changes[i].e.entity.clone())
    }
    pub(super) fn reveal_row(&mut self, id: &str) {
        let g = Layout::new(self.t.rows().len());
        let row = self.t.rows().iter().position(|x| x == id).unwrap_or(0);
        self.view.scroll = ((row as f64 + 0.5) * g.row - (g.h - AXIS) / 2.)
            .clamp(0., g.scroll_max(self.t.rows().len()))
    }
    fn run_hit(&self, x: f64, y: f64) -> Option<usize> {
        if self.t.run_lanes.is_empty() || y < AXIS {
            return None;
        }
        let g = Layout::new(self.t.run_lanes.len());
        let id = self
            .t
            .run_lanes
            .get(((y - AXIS + self.view.scroll) / g.row) as usize)?;
        self.t
            .runs
            .iter()
            .enumerate()
            .filter(|(_, r)| &r.id == id)
            .filter_map(|(i, r)| {
                let d = (g.pos(&self.view, r.start?) - x).abs();
                (d < 14.).then_some(((d * 100.) as i64, i))
            })
            .min()
            .map(|x| x.1)
    }
    fn hit(&self, x: f64, y: f64) -> Option<usize> {
        let g = Layout::new(self.t.rows().len());
        if y < AXIS || x < g.left {
            return None;
        }
        let n = ((y - AXIS + self.view.scroll) / g.row) as usize;
        let id = self.t.lanes.get(n)?;
        self.t
            .changes
            .iter()
            .enumerate()
            .filter(|(_, c)| &c.e.entity == id)
            .filter_map(|(i, c)| {
                let dist = (g.pos(&self.view, c.e.at) - x).abs();
                (dist <= if g.small { 15. } else { 11. }).then_some(((dist * 100.) as i64, i))
            })
            .min()
            .map(|x| x.1)
    }
    pub(super) fn draw(&self) {
        let canvas: HtmlCanvasElement = el("chart").unchecked_into();
        let g = Layout::new(self.t.rows().len());
        let v = &self.view;
        let Layout {
            w,
            h,
            left,
            row,
            small,
        } = g;
        let dpr = win().device_pixel_ratio().min(3.);
        if w <= 0. || h <= 0. {
            return;
        }
        canvas.set_width((w * dpr) as u32);
        canvas.set_height((h * dpr) as u32);
        let c: Paint = canvas.get_context("2d").unwrap().unwrap().unchecked_into();
        let _ = c.scale(dpr, dpr);
        c.set_text_baseline("middle");
        let mono = "11px Consolas, monospace";
        el("tip").set_hidden(true);
        if self.t.rows().is_empty() {
            c.set_text_align("center");
            label(
                &c,
                tr(
                    self.lang,
                    "로그북 또는 기록 파일을 추가하세요",
                    "Add a logbook or history file",
                ),
                w / 2.,
                h / 2.,
                "#98aabb",
                "14px sans-serif",
            );
            return;
        }
        let step = tick(v.span, if small { g.dx() * 1.35 } else { g.dx() });
        let mut at = ((v.center - v.span / 2.) / step).ceil() * step;
        c.set_fill_style_str("#111a28");
        c.fill_rect(0., 0., w, AXIS);
        c.set_text_align("center");
        while at <= v.center + v.span / 2. {
            let x = g.pos(v, at as i64).round() + 0.5;
            let ms = at as i64;
            let s = if step >= 86400000. {
                time::fmt_date(ms, offset(ms))
            } else if step < 1000. {
                time::fmt_clock(ms, offset(ms), true)
            } else {
                clock(ms)
            };
            let len = s.len() as f64 * 3.3;
            if x > left + 4. && x < w - 4. {
                line(&c, "#253041", x, AXIS, x, h, 1.);
                if left + len + 2. < w - len - 2. {
                    label(
                        &c,
                        &s,
                        x.clamp(left + len + 2., w - len - 2.),
                        AXIS / 2.,
                        "#91a2ba",
                        mono,
                    )
                }
            }
            at += step;
        }
        c.set_text_align("left");
        label(
            &c,
            if self.t.lanes.is_empty() {
                tr(self.lang, "실행 기록", "Runs")
            } else {
                tr(self.lang, "엔티티", "Entity")
            },
            16.,
            AXIS / 2.,
            "#91a2ba",
            "12px sans-serif",
        );
        line(&c, "#283345", left, 0., left, h, 1.);
        line(&c, "#283345", 0., AXIS, w, AXIS, 1.);
        c.save();
        c.begin_path();
        c.rect(0., AXIS, w, h);
        c.clip();
        let focus = v.hover.or(self.selected);
        let time = focus
            .map(|i| self.t.changes[i].e.at)
            .or_else(|| self.run.and_then(|i| self.t.runs[i].start));
        let conflicts: std::collections::HashSet<_> = self
            .findings
            .iter()
            .flat_map(|f| f.markers.iter().copied())
            .collect();
        for (k, id) in self.t.rows().iter().enumerate() {
            let y = AXIS + (k as f64 + 0.5) * row - v.scroll.min(g.scroll_max(self.t.rows().len()));
            if y + row / 2. < AXIS || y - row / 2. > h {
                continue;
            }
            let color = COLORS[k % 6];
            if focus.is_some_and(|i| self.t.changes[i].e.entity == *id) {
                c.set_fill_style_str("#56e2d009");
                c.fill_rect(0., y - row / 2., w, row)
            }
            line(&c, "#222e3e", 0., y + row / 2., w, y + row / 2., 1.);
            if self.t.lanes.is_empty() {
                let runs = self.t.runs.iter().enumerate().filter(|(_, r)| &r.id == id);
                let name = runs
                    .clone()
                    .next()
                    .map(|(_, r)| r.alias.as_str())
                    .unwrap_or_default();
                let name = if name.is_empty() {
                    tr(self.lang, "알 수 없음", "Unknown")
                } else {
                    name
                };
                c.save();
                c.begin_path();
                c.rect(0., 0., left - 5., h);
                c.clip();
                label(
                    &c,
                    &clip(name, if small { 12 } else { 23 }),
                    12.,
                    y,
                    "#e3ebf7",
                    "600 13px sans-serif",
                );
                c.restore();
                c.save();
                c.begin_path();
                c.rect(left, AXIS, g.dx(), h);
                c.clip();
                line(&c, "#354458", left, y, w, y, 1.);
                for (i, r) in runs {
                    if let Some(at) = r.start {
                        let x = g.pos(v, at);
                        if let Some(end) = r.end {
                            line(&c, color, x, y, g.pos(v, end), y, 5.)
                        }
                        if self.run == Some(i) {
                            dot(&c, "#ffffff", x, y, 9.)
                        }
                        dot(&c, "#0f1825", x, y, 7.);
                        dot(&c, color, x, y, 5.);
                    }
                }
                c.restore();
                continue;
            }
            let tx = if small { 9. } else { 54. };
            if !small {
                let shape = match id.split('.').next().unwrap_or("") {
                    "light" => GLYPHS[0],
                    "sensor" => GLYPHS[5],
                    "binary_sensor" if id.contains("motion") => GLYPHS[1],
                    "binary_sensor" => GLYPHS[4],
                    "fan" | "switch" if id.contains("fan") => GLYPHS[3],
                    "input_boolean" => GLYPHS[2],
                    _ => "M12 3v9M6 6a9 9 0 1 0 12 0",
                };
                c.save();
                let _ = c.translate(29., y);
                dot(&c, &format!("{color}18"), 0., 0., 16.);
                let _ = c.scale(0.83, 0.83);
                let _ = c.translate(-12., -12.);
                c.set_line_width(1.85);
                c.set_line_cap("round");
                c.set_stroke_style_str(color);
                if let Ok(p) = Path2d::new_with_path_string(shape) {
                    c.stroke_with_path(&p)
                }
                c.restore()
            }
            c.save();
            c.begin_path();
            c.rect(0., y - row / 2., left - 5., row);
            c.clip();
            let name = self.name(id);
            label(
                &c,
                &clip(&name, if small { 17 } else { 20 }),
                tx,
                y - if small { 0. } else { 9. },
                "#e3ebf7",
                if small && name.chars().count() >= 15 {
                    "600 11px sans-serif"
                } else if small {
                    "600 12px sans-serif"
                } else {
                    "600 14px sans-serif"
                },
            );
            if !small {
                label(
                    &c,
                    &clip(id, 22),
                    tx,
                    y + 12.,
                    "#899ab3",
                    "10.5px Consolas, monospace",
                )
            }
            c.restore();
            let events: Vec<_> = self
                .t
                .changes
                .iter()
                .enumerate()
                .filter(|(_, e)| &e.e.entity == id)
                .collect();
            c.save();
            c.begin_path();
            c.rect(left, AXIS, g.dx(), h);
            c.clip();
            for (n, (i, e)) in events.iter().enumerate() {
                let x = g.pos(v, e.e.at);
                let end = events
                    .get(n + 1)
                    .map_or(w, |(_, next)| g.pos(v, next.e.at))
                    .min(w);
                if x > w + 10. || end < left - 10. {
                    continue;
                }
                let state = e.e.state.as_deref().unwrap_or("");
                let active = !matches!(
                    state,
                    "off" | "closed" | "unavailable" | "unknown" | "idle" | "not_home"
                );
                let begin = x.max(left);
                let size = if small { 16. } else { 22. };
                if active {
                    c.set_fill_style_str(&format!("{color}33"));
                    c.fill_rect(begin, y - size / 2., end - begin, size);
                    line(&c, color, begin, y - size / 2., end, y - size / 2., 2.);
                    line(&c, color, x, y, x, y - size / 2., 2.);
                    if n + 1 < events.len() {
                        line(&c, color, end, y - size / 2., end, y, 2.)
                    }
                    if end - begin > state.chars().count() as f64 * 7. + 16.
                        && !conflicts.contains(i)
                    {
                        label(
                            &c,
                            &clip(state, 28),
                            begin + 9.,
                            y + 1.,
                            color,
                            "bold 11px Consolas, monospace",
                        )
                    }
                } else {
                    line(&c, "#405068", begin, y, end, y, 3.);
                }
                if conflicts.contains(i) {
                    dot(&c, "#ff727638", x, y, 12.);
                    dot(&c, "#ff747b", x, y, 8.);
                }
                if focus == Some(*i) {
                    dot(&c, "#ffffff", x, y, 8.)
                }
                dot(&c, "#0f1825", x, y, 5.7);
                dot(&c, if active { color } else { "#8293ac" }, x, y, 3.6);
            }
            c.restore()
        }
        c.restore();
        if let Some(ms) = time {
            let x = g.pos(v, ms);
            if x >= left && x <= w {
                line(&c, "#bfefff91", x, AXIS, x, h, 1.);
                let bx = x.clamp(left + 34., w.max(left + 68.) - 34.);
                c.set_fill_style_str("#60dfcf");
                c.fill_rect(bx - 33., 6., 66., 23.);
                c.set_text_align("center");
                label(
                    &c,
                    &clock(ms),
                    bx,
                    18.,
                    "#0e1b27",
                    "bold 12px Consolas, monospace",
                )
            }
        }
        if let Some(i) = v.hover {
            let e = &self.t.changes[i];
            let tip = el("tip");
            tip.set_hidden(false);
            tip.set_text_content(Some(&format!(
                "{} · {}\n{}",
                self.name(&e.e.entity),
                e.e.state.as_deref().unwrap_or(""),
                self.t.label(&e.cause, self.lang)
            )));
            let y = self
                .t
                .lanes
                .iter()
                .position(|id| id == &e.e.entity)
                .unwrap_or_default() as f64
                * row
                + AXIS
                - v.scroll;
            let x = (g.pos(v, e.e.at) + 12.)
                .min(w - tip.offset_width() as f64 - 6.)
                .max(0.);
            let _ = tip.style().set_property("left", &format!("{x}px"));
            let _ = tip.style().set_property(
                "top",
                &format!(
                    "{}px",
                    (y + row / 2. + 12.).min(h - tip.offset_height() as f64 - 4.)
                ),
            );
        }
    }
}

fn distance(v: &View) -> f64 {
    let mut it = v.points.values();
    match (it.next(), it.next()) {
        (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1).max(1.),
        _ => 1.,
    }
}
pub(super) fn init() {
    let canvas = el("chart");
    let resize = Closure::<dyn FnMut()>::new(|| {
        update(|a| {
            let g = Layout::new(a.t.rows().len());
            a.view.scroll = a.view.scroll.min(g.scroll_max(a.t.rows().len()));
            a.draw()
        })
    });
    let observer = ResizeObserver::new(resize.as_ref().unchecked_ref()).unwrap();
    observer.observe(&el("plot"));
    resize.forget();
    listen(&canvas, "wheel", |e: WheelEvent| {
        e.prevent_default();
        update(|a| {
            let g = Layout::new(a.t.rows().len());
            a.view.hover = None;
            if (e.offset_x() as f64) < g.left || e.shift_key() {
                a.view.scroll =
                    (a.view.scroll + e.delta_y()).clamp(0., g.scroll_max(a.t.rows().len()))
            } else {
                a.view.zoom(
                    if e.delta_y() > 0. { 1.22 } else { 0.82 },
                    (e.offset_x() as f64 - g.left) / g.dx() - 0.5,
                )
            }
            a.draw()
        })
    });
    let pos = |e: &PointerEvent| (e.offset_x() as f64, e.offset_y() as f64);
    listen(&canvas, "pointerdown", move |e: PointerEvent| {
        let _ = el("chart").set_pointer_capture(e.pointer_id());
        update(|a| {
            a.view.points.insert(e.pointer_id(), pos(&e));
            a.view.start = (a.view.points.len() == 1).then_some(pos(&e));
        })
    });
    listen(&canvas, "pointermove", move |e: PointerEvent| {
        update(|a| {
            let (x, y) = pos(&e);
            let id = e.pointer_id();
            let g = Layout::new(a.t.rows().len());
            if let Some(&(px, py)) = a.view.points.get(&id) {
                let old = distance(&a.view);
                a.view.points.insert(id, (x, y));
                a.view.hover = None;
                if a.view.points.len() > 1 {
                    let mid = a.view.points.values().map(|p| p.0).sum::<f64>()
                        / a.view.points.len() as f64;
                    a.view
                        .zoom(old / distance(&a.view), (mid - g.left) / g.dx() - 0.5);
                } else {
                    if a.view.start.is_some_and(|s| (s.0 - x).hypot(s.1 - y) > 5.) {
                        a.view.start = None
                    }
                    a.view.center -= (x - px) * a.view.span / g.dx();
                    a.view.scroll =
                        (a.view.scroll + py - y).clamp(0., g.scroll_max(a.t.rows().len()))
                }
            } else {
                let hit = a.hit(x, y);
                if hit == a.view.hover {
                    if !a.t.run_lanes.is_empty() {
                        let _ = el("chart").style().set_property(
                            "cursor",
                            if a.run_hit(x, y).is_some() {
                                "pointer"
                            } else {
                                "grab"
                            },
                        );
                    }
                    return;
                }
                a.view.hover = hit;
                let _ = el("chart")
                    .style()
                    .set_property("cursor", if hit.is_some() { "pointer" } else { "grab" });
            }
            a.draw()
        })
    });
    for name in ["pointerup", "pointercancel", "pointerleave"] {
        listen(&canvas, name, move |e: PointerEvent| {
            update(|a| {
                let (x, y) = pos(&e);
                a.view.points.remove(&e.pointer_id());
                a.view.hover = None;
                if a.view.start.take().is_some() && name == "pointerup" {
                    if let Some(i) = a.hit(x, y) {
                        a.choose(i);
                        a.panel()
                    } else if let Some(i) = a.run_hit(x, y) {
                        a.run = Some(i);
                        a.tab = 0;
                        a.panel()
                    }
                }
                a.draw()
            })
        })
    }
}
