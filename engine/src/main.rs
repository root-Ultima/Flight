//! Flight web content process. The UI owns navigation and the page viewport.
//! Only fixed browser commands and typed JSON cross the process boundary.
mod controls;
mod diagnostics;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use serde_json::{Value, json};
use servo::{
    self as web, DevicePoint, InputEvent, JSValue, Modifiers, RenderingContext, WebView,
    WebViewDelegate,
};
use std::{
    cell::Cell,
    io::{self, BufRead, Write},
    rc::Rc,
    time::{Duration, Instant},
};
use url::Url;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    raw_window_handle::{HasDisplayHandle, HasWindowHandle},
    window::Window,
};

#[derive(Debug)]
enum Msg {
    Wake,
    Command(Value),
    Exit,
}
#[derive(Clone)]
struct Wake(EventLoopProxy<Msg>, Arc<AtomicBool>);
impl web::EventLoopWaker for Wake {
    fn clone_box(&self) -> Box<dyn web::EventLoopWaker> {
        Box::new(self.clone())
    }
    fn wake(&self) {
        if !self.1.swap(true, Ordering::AcqRel) {
            let _ = self.0.send_event(Msg::Wake);
        }
    }
}

fn send(v: Value) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "FLIGHT {v}");
    let _ = out.flush();
}
struct Signals {
    controls: controls::Controls,
    dirty: Cell<bool>,
    animate: Cell<bool>,
}
impl WebViewDelegate for Signals {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.dirty.set(true)
    }
    fn notify_animating_changed(&self, _: WebView, b: bool) {
        self.animate.set(b)
    }
    fn notify_history_changed(&self, _: WebView, entries: Vec<Url>, current: usize) {
        send(json!({"back":current>0,"forward":current+1<entries.len()}))
    }
    fn notify_url_changed(&self, _: WebView, u: Url) {
        send(json!({"url":u.as_str()}))
    }
    fn notify_page_title_changed(&self, _: WebView, t: Option<String>) {
        send(json!({"title":t.unwrap_or_default()}))
    }
    fn notify_cursor_changed(&self, _: WebView, cursor: web::Cursor) {
        send(json!({"cursor":format!("{cursor:?}")}))
    }
    fn notify_status_text_changed(&self, _: WebView, status: Option<String>) {
        send(json!({"link":status.unwrap_or_default().chars().take(4096).collect::<String>()}))
    }
    fn show_embedder_control(&self, view: WebView, control: web::EmbedderControl) {
        self.controls.show(view, control)
    }
    fn hide_embedder_control(&self, _: WebView, id: web::EmbedderControlId) {
        self.controls.hide(id)
    }
    fn request_permission(&self, _: WebView, request: web::PermissionRequest) {
        // This API has no requesting-frame origin. Never infer it from the
        // top-level page, which could embed a different origin.
        request.deny();
    }
    fn notify_load_status_changed(&self, _: WebView, status: web::LoadStatus) {
        send(json!({"status":format!("{status:?}")}))
    }
    fn show_console_message(&self, _: WebView, level: web::ConsoleLogLevel, message: String) {
        if matches!(format!("{level:?}").as_str(), "Error") {
            diagnostics::record("console_error", 0);
        }
        if std::env::args().nth(2).as_deref() == Some("--probe")
            && matches!(format!("{level:?}").as_str(), "Error" | "Warn")
        {
            send(json!({"console":message.chars().take(160).collect::<String>()}))
        }
    }
    fn notify_crashed(&self, _: WebView, _: String, _: Option<String>) {
        send(json!({"error":"Page engine stopped. Reload or use Reader."}))
    }
    fn request_navigation(&self, _: WebView, request: web::NavigationRequest) {
        if matches!(request.url.scheme(), "http" | "https" | "about" | "blob") {
            request.allow()
        } else {
            request.deny()
        }
    }
}
struct Page {
    view: WebView,
    engine: web::Servo,
    surface: Rc<web::WindowRenderingContext>,
    window: Window,
    signals: Rc<Signals>,
    size: PhysicalSize<u32>,
    scale: f32,
    active: bool,
    waiting: bool,

    bands: bool,
    patches: bool,
    previous: Vec<u8>,
    last: Instant,
}
struct App {
    page: Option<Page>,
    wake: Wake,
    url: Url,
    probe: bool,
}
fn main() {
    let Ok(url) = Url::parse(&std::env::args().nth(1).unwrap_or_default()) else {
        return;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return;
    }
    // Wait for the desktop to attach our lifetime job before starting Servo.
    #[cfg(windows)]
    if std::env::args().nth(2).as_deref() == Some("--managed") {
        let mut signal = String::new();
        if io::stdin().read_line(&mut signal).is_err() || signal.trim() != "start" {
            return;
        }
    }
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let ev = EventLoop::<Msg>::with_user_event().build().unwrap();
    let tx = ev.create_proxy();
    diagnostics::start();
    let wake = Wake(tx.clone(), Default::default());
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str(&line) {
                let _ = tx.send_event(Msg::Command(v));
            }
        }
        let _ = tx.send_event(Msg::Exit);
    });
    let mut app = App {
        page: None,
        wake,
        url,
        probe: std::env::args().nth(2).as_deref() == Some("--probe"),
    };
    ev.run_app(&mut app).unwrap();
}
impl ApplicationHandler<Msg> for App {
    fn resumed(&mut self, ev: &ActiveEventLoop) {
        if self.page.is_some() {
            return;
        }
        let size = PhysicalSize::new(1080, 680);
        let window = ev
            .create_window(
                Window::default_attributes()
                    .with_visible(false)
                    .with_inner_size(size),
            )
            .unwrap();
        let surface = Rc::new(
            web::WindowRenderingContext::new(
                ev.display_handle().unwrap(),
                window.window_handle().unwrap(),
                size,
            )
            .unwrap(),
        );
        let _ = surface.make_current();
        let mut prefs = web::Preferences::default();
        prefs.dom_webgl2_enabled = true;
        prefs.dom_web_animations_enabled = true;
        prefs.dom_fontface_enabled = true;
        prefs.dom_indexeddb_enabled = true;
        prefs.dom_intersection_observer_enabled = true;
        prefs.dom_storage_manager_api_enabled = true;
        prefs.dom_offscreen_canvas_enabled = true;
        prefs.dom_adoptedstylesheet_enabled = true;
        prefs.dom_webrtc_transceiver_enabled = cfg!(feature = "media");

        prefs.dom_webrtc_enabled = cfg!(feature = "media");
        let engine = web::ServoBuilder::default()
            .preferences(prefs)
            .event_loop_waker(Box::new(self.wake.clone()))
            .build();
        let signals = Rc::new(Signals {
            controls: Default::default(),
            dirty: Cell::new(true),
            animate: Cell::new(false),
        });
        let manager = Rc::new(web::UserContentManager::new(&engine));
        manager.add_script(Rc::new(web::UserScript::new(
            concat!(include_str!("cache.js"), "\n", include_str!("dark.js")).into(),
            None,
        )));
        manager.add_script(Rc::new(web::UserScript::new(
            concat!(
                include_str!("svg.js"),
                "\n",
                include_str!("select.js"),
                "\n",
                include_str!("results.js")
            )
            .into(),
            None,
        )));
        if cfg!(feature = "media") {
            manager.add_script(Rc::new(web::UserScript::new(
                include_str!("media.js").into(),
                None,
            )));
        }
        if self.probe {
            manager.add_script(Rc::new(web::UserScript::new(r#"
 window.addEventListener("error",e=>{(window.__flightErrors??=[]).push(String(e.message+" "+e.filename+":"+e.lineno+":"+e.colno+" "+e.error?.stack).slice(0,450))});
 window.addEventListener("unhandledrejection",e=>{(window.__flightErrors??=[]).push(String(e.reason+" "+e.reason?.stack).slice(0,450))});
 "#.into(),None)));
        }
        let view = web::WebViewBuilder::new(&engine, surface.clone())
            .user_content_manager(manager)
            .url(self.url.clone())
            .delegate(signals.clone())
            .build();
        view.notify_theme_change(web::Theme::Dark);
        view.show();
        view.set_focused(true);
        self.page = Some(Page {
            view,
            engine,
            surface,
            window,
            signals,
            size,
            scale: 1.,
            active: true,
            waiting: false,

            bands: false,
            patches: false,
            previous: Vec::new(),
            last: Instant::now(),
        });
        send(json!({"ready":true}));
    }
    fn user_event(&mut self, ev: &ActiveEventLoop, msg: Msg) {
        if matches!(msg, Msg::Wake) {
            self.wake.1.store(false, Ordering::Release);
        }
        if matches!(msg, Msg::Exit) {
            ev.exit();
            return;
        }
        let Some(p) = &mut self.page else { return };
        if let Msg::Command(v) = msg {
            p.command(v, self.probe)
        }
        let t = Instant::now();
        p.engine.spin_event_loop();
        if t.elapsed().as_millis() > 32 {
            diagnostics::record("event_loop", t.elapsed().as_millis());
        }
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: winit::window::WindowId, _: WindowEvent) {}
    fn about_to_wait(&mut self, ev: &ActiveEventLoop) {
        let Some(p) = &mut self.page else { return };
        let due = p.last + Duration::from_millis(16);
        if p.active && !p.waiting && (p.signals.dirty.get() || p.signals.animate.get()) {
            if !p.signals.dirty.get() && Instant::now() < due {
                ev.set_control_flow(ControlFlow::WaitUntil(due));
                return;
            }
            p.last = Instant::now();

            // User events have already advanced Servo. Only animation timers
            // need an extra tick when no frame has arrived.
            if !p.signals.dirty.get() {
                p.engine.spin_event_loop();
            }
            let painting = Instant::now();
            if p.last.elapsed().as_millis() > 16 {
                diagnostics::record("animation_tick", p.last.elapsed().as_millis());
            }
            p.signals.dirty.set(false);
            p.view.paint();
            let painted = Instant::now();
            if painting.elapsed().as_millis() > 16 {
                diagnostics::record("paint", painting.elapsed().as_millis());
            }
            let (w, h) = (p.size.width, p.size.height);
            if let Some(img) = p.surface.read_to_image(web::DeviceIntRect::new(
                web::DeviceIntPoint::zero(),
                web::DeviceIntPoint::new(w as i32, h as i32),
            )) {
                if painted.elapsed().as_millis() > 10 {
                    diagnostics::record("readback", painted.elapsed().as_millis());
                }
                if self.probe {
                    let mut hash = 0u32;
                    for byte in img.as_raw().iter().step_by(733) {
                        hash = hash.wrapping_mul(31).wrapping_add(*byte as u32);
                    }
                    send(json!({"frame":hash}));
                } else {
                    let stride = img.width() as usize * 4;
                    let height = img.height();
                    let width = img.width();
                    let data = img.into_raw();
                    let range = changed_rows(&p.previous, &data, stride);
                    if !range.is_empty() {
                        let rows = range.start * stride..range.end * stride;
                        let band = &data[rows.clone()];
                        let mut columns = 0..stride;
                        if p.patches && p.previous.len() == data.len() {
                            columns = changed_columns(&p.previous[rows], band, stride);
                        }
                        let mut out = io::stdout().lock();
                        let header = json!({"width":columns.len()/4,"height":range.len(),"x":columns.start/4,"y":range.start,"fullHeight":height,"fullWidth":width});
                        if writeln!(out, "FLIGHT {header}")
                            .and_then(|_| {
                                if columns.len() == stride {
                                    return out.write_all(band);
                                }
                                let mut packed = std::io::BufWriter::with_capacity(65536, &mut out);
                                for row in band.chunks_exact(stride) {
                                    packed.write_all(&row[columns.clone()])?;
                                }
                                packed.flush()
                            })
                            .and_then(|_| out.flush())
                            .is_err()
                        {
                            ev.exit();
                            return;
                        }
                        p.waiting = true;
                    }
                    if p.bands && p.active {
                        p.previous = data;
                    }
                }
            }
            p.surface.present();
            if p.last.elapsed().as_millis() > 32 {
                diagnostics::record("frame_total", p.last.elapsed().as_millis());
            }
        }
        ev.set_control_flow(if p.signals.animate.get() && p.active && !p.waiting {
            ControlFlow::WaitUntil(p.last + Duration::from_millis(16))
        } else {
            ControlFlow::Wait
        });
    }
}
impl Page {
    fn command(&mut self, v: Value, probe: bool) {
        let n = |key: &str| v[key].as_f64().unwrap_or_default();
        let point = DevicePoint::new(n("x") as f32, n("y") as f32);
        let event = match v["cmd"].as_str().unwrap_or_default() {
            "resolve" => {
                self.signals.controls.resolve(&v);
                return;
            }
            "text" => {
                self.view
                    .evaluate_javascript("document.body?.innerText?.slice(0,6000)", |r| {
                        if let Ok(JSValue::String(s)) = r {
                            send(json!({"text":s}))
                        }
                    });
                return;
            }
            "ack" => {
                if self.waiting && self.last.elapsed().as_millis() > 50 {
                    diagnostics::record("frame_ack", self.last.elapsed().as_millis());
                }
                self.waiting = false;
                return;
            }
            "active" => {
                self.active = v["on"] == true;
                self.previous = Vec::new();
                if self.active {
                    self.view.show();
                    self.signals.dirty.set(true)
                } else {
                    self.view.set_focused(false);
                    self.view.hide()
                }
                return;
            }
            "size" => {
                self.bands = v["bands"] == true;
                self.patches = self.bands && v["patches"] == true;
                self.previous = Vec::new();
                self.size = PhysicalSize::new(
                    n("w").clamp(1., 4096.) as u32,
                    n("h").clamp(1., 4096.) as u32,
                );
                self.scale = n("scale").clamp(0.25, 4.) as f32;
                let _ = self.window.request_inner_size(self.size);
                self.view
                    .set_hidpi_scale_factor(euclid::Scale::new(self.scale));
                self.view.resize(self.size);
                self.signals.dirty.set(true);
                return;
            }
            "back" => {
                self.view.go_back(1);
                return;
            }
            "forward" => {
                self.view.go_forward(1);
                return;
            }
            "reload" => {
                self.view.reload();
                return;
            }
            "url" => {
                if let Ok(url) = Url::parse(v["url"].as_str().unwrap_or(""))
                    && matches!(url.scheme(), "http" | "https")
                {
                    self.view.load(url)
                }
                return;
            }
            "zoom" => {
                self.view.set_page_zoom(n("factor").clamp(0.4, 3.) as f32);
                return;
            }
            "paste" => InputEvent::Ime(web::ImeEvent::Commit(
                v["text"].as_str().unwrap_or("").into(),
            )),
            "focus" => {
                self.view.set_focused(v["on"] == true);
                return;
            }
            "leave" => InputEvent::MouseLeftViewport(web::MouseLeftViewportEvent {
                focus_moving_to_another_iframe: false,
            }),
            "move" => InputEvent::MouseMove(web::MouseMoveEvent::new(point.into())),
            "button" => InputEvent::MouseButton(web::MouseButtonEvent::new(
                if v["down"] == true {
                    web::MouseButtonAction::Down
                } else {
                    web::MouseButtonAction::Up
                },
                if v["middle"] == true {
                    web::MouseButton::Auxiliary
                } else if v["right"] == true {
                    web::MouseButton::Secondary
                } else {
                    web::MouseButton::Primary
                },
                point.into(),
            )),
            "wheel" => InputEvent::Wheel(web::WheelEvent::new(
                web::WheelDelta {
                    x: n("dx"),
                    y: n("dy"),
                    z: 0.,
                    mode: web::WheelMode::DeltaPixel,
                },
                point.into(),
                Modifiers::empty(),
            )),
            "key" => {
                let s = v["key"].as_str().unwrap_or_default();
                let key = if v["text"] == true {
                    web::Key::Character(s.to_owned())
                } else {
                    match s.parse::<web::NamedKey>() {
                        Ok(k) => web::Key::Named(k),
                        Err(_) => return,
                    }
                };
                let mut mods = Modifiers::empty();
                if v["shift"] == true {
                    mods |= Modifiers::SHIFT
                }
                if v["ctrl"] == true {
                    mods |= Modifiers::CONTROL
                }
                InputEvent::Keyboard(web::KeyboardEvent::new_without_event(
                    if v["down"] == true {
                        web::KeyState::Down
                    } else {
                        web::KeyState::Up
                    },
                    key,
                    physical_code(s, v["code"].as_str()),
                    web::Location::Standard,
                    mods,
                    v["repeat"] == true,
                    false,
                ))
            }
            "graphics" if probe => {
                self.view
                    .evaluate_javascript(include_str!("gpu.js"), |res| {
                        send(json!({"graphics":format!("{res:?}")}))
                    });
                return;
            }
            "probe" if probe => {
                self.view
                    .evaluate_javascript(include_str!("probe.js"), |res| match res {
                        Ok(JSValue::String(data)) => {
                            send(json!({"result":serde_json::from_str::<Value>(&data).ok()}))
                        }
                        other => send(json!({"result":null,"cause":format!("{other:?}")})),
                    });
                return;
            }
            _ => return,
        };
        self.view.notify_input_event(event);
    }
}

// Contiguous rows keep IPC to one payload even when many objects move.
fn changed_rows(old: &[u8], new: &[u8], stride: usize) -> std::ops::Range<usize> {
    let rows = new.len() / stride;
    if old.len() != new.len() {
        return 0..rows;
    }
    let mut pairs = old.chunks_exact(stride).zip(new.chunks_exact(stride));
    let Some(first) = pairs.position(|(a, b)| a != b) else {
        return 0..0;
    };
    let tail = pairs.rev().take_while(|(a, b)| a == b).count();
    first..rows - tail
}

fn physical_code(key: &str, supplied: Option<&str>) -> web::Code {
    if let Some(code) = supplied.and_then(|s| s.parse().ok()) {
        return code;
    }
    let name = match key.as_bytes() {
        [b'a'..=b'z' | b'A'..=b'Z'] => format!("Key{}", key.to_ascii_uppercase()),
        [b'0'..=b'9'] => format!("Digit{key}"),
        [b' '] => "Space".into(),
        _ => key.to_owned(),
    };
    name.parse().unwrap_or(web::Code::Unidentified)
}

// Bound horizontal scanning by checking only the still-unchanged margins.
// Large animations generally touch both edges, so skip packing nearly full rows.
fn changed_columns(old: &[u8], new: &[u8], stride: usize) -> std::ops::Range<usize> {
    let mut left = stride;
    let mut right: usize = 0;
    for (a, b) in old.chunks_exact(stride).zip(new.chunks_exact(stride)) {
        // Compare equal margins in bulk on mostly static pages.
        if a[..left] == b[..left] && a[right..] == b[right..] {
            continue;
        }
        if let Some(i) = a[..left]
            .chunks_exact(4)
            .zip(b[..left].chunks_exact(4))
            .position(|(x, y)| x != y)
        {
            left = i * 4;
        }
        if let Some(i) = a[right..]
            .chunks_exact(4)
            .zip(b[right..].chunks_exact(4))
            .rposition(|(x, y)| x != y)
        {
            right += (i + 1) * 4;
        }
        if right.saturating_sub(left) >= stride * 3 / 4 {
            return 0..stride;
        }
    }
    if left >= right {
        0..stride
    } else {
        left..right
    }
}
