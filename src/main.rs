#![windows_subsystem = "windows"]
mod ai;
mod compat;
mod engine;
#[cfg(windows)]
mod job;
mod live;
mod widgets;
mod youtube;

mod shell;
mod view;
use eframe::egui::*;
use engine::*;
use shell::*;
use std::sync::mpsc::{Receiver, channel};
fn task<T: Send + 'static>(
    c: &Context,
    f: impl FnOnce() -> engine::Result<T> + Send + 'static,
) -> Receiver<std::result::Result<T, String>> {
    let (tx, rx) = channel();
    let c = c.clone();
    std::thread::spawn(move || {
        let _ = tx.send(f().map_err(|e| e.to_string()));
        c.request_repaint();
    });
    rx
}
type Pending<T> = Option<Receiver<std::result::Result<T, String>>>;
#[derive(Default)]
struct Tab {
    history: Vec<String>,
    pos: usize,
    bar: String,
    query: String,
    page: Page,
    view: Option<view::View>,
    live: Option<live::Live>,
    reader: bool,
    busy: Pending<(String, Page)>,
    error: String,
}
impl Tab {
    fn url(&self) -> &str {
        self.history.get(self.pos).map(String::as_str).unwrap_or("")
    }
    fn load(&mut self, c: &Context) {
        self.bar = self.url().into();
        self.view = None;
        self.page = Page::default();
        self.error.clear();
        let url = self.bar.clone();
        if !self.reader {
            self.busy = None;
            if let Some(live) = self.live.as_mut().filter(|v| !v.failed) {
                live.send(serde_json::json!({"cmd":"url","url":url}));
                live.loading = true;
                return;
            }
            self.live = live::Live::open(c, &url);
            if self.live.is_some() {
                return;
            }
        } else {
            self.live = None
        }

        self.busy = Some(task(c, move || fetch(&url)));
    }
    fn visit(&mut self, c: &Context, url: String) {
        self.history.truncate(self.pos + 1);
        self.pos = self.history.len();
        self.history.push(url);
        self.load(c);
    }
}
#[derive(Default)]
struct Flight {
    tabs: Vec<Tab>,
    i: usize,
    closed: Vec<(Vec<String>, usize)>,
    ai: bool,
    assistant: ai::Assistant,
    marks: Vec<String>,
    focus: bool,
}
impl eframe::App for Flight {
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        let key = |k| c.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));

        let mut close = None;
        if c.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::T))
            && let Some((history, pos)) = self.closed.pop()
        {
            let mut t = Tab {
                history,
                pos,
                ..Tab::default()
            };
            if !t.url().is_empty() {
                t.load(c)
            }
            self.tabs.push(t);
            self.i = self.tabs.len() - 1;
        }
        let mut new = key(Key::T);
        if c.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab)) {
            self.i = (self.i + self.tabs.len() - 1) % self.tabs.len()
        }
        if key(Key::W) {
            close = Some(self.i)
        }
        if c.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Tab)) {
            self.i = (self.i + 1) % self.tabs.len()
        }
        self.focus |= key(Key::L);
        for (j, t) in self.tabs.iter_mut().enumerate() {
            if let Some(live) = &mut t.live {
                live.tick(
                    c,
                    j == self.i,
                    &mut t.bar,
                    &mut t.history[t.pos],
                    &mut t.page,
                    &mut t.error,
                );
            }

            if let Some(res) = t.busy.as_ref().and_then(|r| r.try_recv().ok()) {
                t.busy = None;
                match res {
                    Ok((url, page)) => {
                        t.history[t.pos] = url.clone();
                        t.bar = url;
                        t.page = page
                    }
                    Err(e) => t.error = e,
                }
            }
        }
        self.strip(c, &mut new, &mut close);
        if let Some(j) = close {
            let t = self.tabs.remove(j);
            self.closed.push((t.history, t.pos));
            if self.closed.len() > 10 {
                self.closed.remove(0);
            }
            if self.tabs.is_empty() {
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            self.i = (self.i - usize::from(j < self.i)).min(self.tabs.len() - 1);
        }
        if new {
            self.i = self.tabs.len();
            self.tabs.push(Tab::default());
            self.focus = true;
        }
        let t = &mut self.tabs[self.i];
        let mut dest = None;
        if let Some(l) = &mut t.live {
            if key(Key::Plus) || key(Key::Equals) {
                l.zoom(1.1)
            }
            if key(Key::Minus) {
                l.zoom(1. / 1.1)
            }
            if key(Key::Num0) {
                l.zoom(0.)
            }
        }

        TopBottomPanel::top("nav")
            .exact_height(52.)
            .frame(Frame::new().fill(BAR).inner_margin(9))
            .show(c, |u| {
                u.horizontal(|u| {
                    u.spacing_mut().item_spacing.x = 5.;
                    u.spacing_mut().interact_size.y = 33.;
                    u.spacing_mut().button_padding = vec2(7., 5.);
                    let go_back = c.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft));
                    let go_forward =
                        c.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowRight));
                    let back = t.live.as_ref().map_or(t.pos > 0, |l| l.back);
                    let forward = t
                        .live
                        .as_ref()
                        .map_or(t.pos + 1 < t.history.len(), |l| l.forward);
                    if arrow(u, back, -1.).clicked() || (go_back && back) {
                        if let Some(l) = &t.live {
                            l.action("back")
                        } else {
                            t.pos -= 1;
                            t.load(c)
                        }
                    }
                    if arrow(u, forward, 1.).clicked() || (go_forward && forward) {
                        if let Some(l) = &t.live {
                            l.action("forward")
                        } else {
                            t.pos += 1;
                            t.load(c)
                        }
                    }
                    if reload(u).clicked() || key(Key::R) || c.input(|i| i.key_pressed(Key::F5)) {
                        if let Some(l) = &t.live
                            && !l.failed
                        {
                            l.action("reload")
                        } else if !t.url().is_empty() {
                            t.load(c)
                        }
                    }
                    u.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(16);
                    u.visuals_mut().widgets.hovered.corner_radius = CornerRadius::same(16);
                    u.visuals_mut().widgets.active.corner_radius = CornerRadius::same(16);
                    u.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    u.visuals_mut().extreme_bg_color = BG;
                    let mut b = TextEdit::singleline(&mut t.bar)
                        .margin(Margin::symmetric(14, 8))
                        .hint_text(
                            RichText::new("Search Google or enter an address")
                                .color(Color32::from_gray(169)),
                        )
                        .desired_width((u.available_width() - 205.).max(120.))
                        .show(u);
                    if self.focus {
                        b.response.request_focus();
                        self.focus = false;
                        b.state.cursor.set_char_range(Some(text::CCursorRange::two(
                            text::CCursor::new(0),
                            text::CCursor::new(t.bar.chars().count()),
                        )));
                        b.state.store(c, b.response.id);
                    }
                    if b.response.lost_focus() && c.input(|i| i.key_pressed(Key::Enter)) {
                        dest = address(&t.bar);
                        if dest.is_none() {
                            t.bar = t.url().into()
                        }
                    }
                    let saved = self.marks.iter().position(|s| s == t.url());
                    if (u
                        .add(
                            Button::new(if saved.is_some() { "Saved" } else { "Save" })
                                .frame(false),
                        )
                        .on_hover_text("Session bookmark")
                        .clicked()
                        || key(Key::D))
                        && !t.url().is_empty()
                    {
                        if let Some(j) = saved {
                            self.marks.remove(j);
                        } else {
                            self.marks.push(t.url().into())
                        }
                    }
                    if u.selectable_label(t.reader, "Reader").clicked() {
                        t.reader = !t.reader;
                        if !t.url().is_empty() {
                            t.load(c)
                        }
                    }
                    if u.selectable_label(self.ai, "Flight AI").clicked() {
                        self.ai = !self.ai
                    }
                });
            });
        if let Some(live) = &mut t.live {
            live.page_text(self.ai);
        }
        if self.ai
            && let Some(url) = self.assistant.show(c, &t.page)
        {
            dest = Some(url)
        }
        if !t.page.forms.is_empty() {
            TopBottomPanel::top("forms").show(c, |u| {
                u.collapsing("Page forms • GET", |u| {
                    ScrollArea::vertical().max_height(180.).show(u, |u| {
                        for f in &mut t.page.forms {
                            u.label(&f.target);
                            for (name, value) in &mut f.fields {
                                u.horizontal(|u| {
                                    u.label(name.as_str());
                                    u.text_edit_singleline(value);
                                });
                            }
                            if u.button("Submit GET").clicked() {
                                dest = f.submit()
                            }
                        }
                    });
                });
            });
        }
        if let Some(live) = &mut t.live
            && !live.failed
        {
            CentralPanel::default()
                .frame(Frame::NONE.fill(BG))
                .show(c, |u| live.show(u));
        } else if !t.reader && !t.page.html.is_empty() {
            if t.view.is_none() {
                t.view = Some(view::View::new(c, t.url(), &t.page.html));
            }
            CentralPanel::default().frame(Frame::NONE).show(c, |u| {
                if let Some(link) = t.view.as_mut().unwrap().show(u) {
                    dest = Some(link)
                }
            });
        } else {
            CentralPanel::default()
                .frame(Frame::new().fill(BG).inner_margin(24))
                .show(c, |u| {
                    ScrollArea::vertical()
                        .id_salt((self.i, t.pos, t.url()))
                        .show(u, |u| {
                            if t.busy.is_some() {
                                u.spinner();
                                u.label("Reading document...");
                            } else if !t.error.is_empty() {
                                u.heading("Could not load this page");
                                u.label(&t.error);
                            } else if t.url().is_empty() {
                                u.vertical_centered(|u| {
                                    home(u, t, &mut dest);
                                    if !self.marks.is_empty() {
                                        u.heading("Saved this session");
                                        for s in &self.marks {
                                            if u.link(s).clicked() {
                                                dest = Some(s.clone())
                                            }
                                        }
                                    }
                                });
                            } else {
                                u.set_max_width(900.);
                                u.small(t.url());
                                u.separator();
                                if t.page.rows.is_empty() {
                                    u.label("No readable text. This page may require JavaScript.");
                                }
                                for (s, link, h) in &t.page.rows {
                                    if let Some(url) = link {
                                        if u.link(s).on_hover_text(url).clicked() {
                                            dest = Some(url.clone())
                                        }
                                    } else if *h {
                                        u.add_space(10.);
                                        u.heading(s);
                                    } else {
                                        u.label(RichText::new(s).size(16.));
                                    }
                                }
                            }
                        });
                });
        }
        if let Some(url) = dest {
            t.visit(c, url)
        }
        if let Some(url) = t.live.as_mut().and_then(|l| l.open_tab.take()) {
            let mut tab = Tab::default();
            tab.visit(c, url);
            self.tabs.push(tab);
        }
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "Flight",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_decorations(cfg!(target_os = "macos"))
                .with_title_shown(false)
                .with_titlebar_shown(false)
                .with_fullsize_content_view(cfg!(target_os = "macos"))
                .with_inner_size([1160., 780.])
                .with_min_inner_size([640., 400.]),
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.set_theme(Theme::Dark);
            let mut v = Visuals::dark();
            v.panel_fill = BAR;
            v.extreme_bg_color = Color32::from_rgb(37, 40, 49);
            v.hyperlink_color = BLUE;
            v.widgets.inactive.bg_fill = Color32::from_rgb(53, 57, 68);
            v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
            v.widgets.inactive.fg_stroke.color = FG;
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.inactive.corner_radius = CornerRadius::same(10);
            cc.egui_ctx.set_visuals(v);
            let mut first = Tab::default();
            let initial = std::env::args().skip(1).find_map(|s| web(&s));
            let focus = initial.is_none();
            if let Some(u) = initial {
                first.visit(&cc.egui_ctx, u.into())
            }
            Ok(Box::new(Flight {
                tabs: vec![first],
                focus,

                ..Default::default()
            }))
        }),
    )
}

fn home(u: &mut Ui, t: &mut Tab, dest: &mut Option<String>) {
    u.add_space((u.ctx().screen_rect().height() * 0.19).max(22.));
    let (logo_rect, _) = u.allocate_exact_size(vec2(88., 73.), Sense::hover());
    logo(u.painter(), logo_rect.center(), 40.);
    u.label(RichText::new("Flight").size(54.).strong().color(FG));
    u.add_space(22.);
    let q = u.add(
        TextEdit::singleline(&mut t.query)
            .id_salt("home")
            .desired_width(480.)
            .margin(Margin::symmetric(20, 15))
            .font(FontId::proportional(16.))
            .hint_text(
                RichText::new("Search Google or enter an address").color(Color32::from_gray(169)),
            ),
    );
    if q.lost_focus() && u.input(|i| i.key_pressed(Key::Enter)) {
        *dest = address(&t.query)
    }
    u.add_space(20.);
    let width = u.available_width().min(392.);
    u.allocate_ui_with_layout(
        vec2(width, 42.),
        Layout::left_to_right(Align::Center),
        |u| {
            for (name, url) in [
                ("Google", "https://www.google.com/"),
                ("Wikipedia", "https://en.wikipedia.org/wiki/Main_Page"),
                ("Rust", "https://www.rust-lang.org/"),
                ("MDN", "https://developer.mozilla.org/"),
            ] {
                if u.add_sized([width / 4. - 7., 36.], Button::new(name).corner_radius(18))
                    .clicked()
                {
                    *dest = Some(url.into())
                }
            }
        },
    );
    u.add_space(22.);
    u.small(if live::executable().is_some() {
        "Web engine enabled   /   Reader available"
    } else {
        "Static mode   /   Web engine not installed"
    });
}
