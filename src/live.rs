use super::*;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, SyncSender},
};

enum Update {
    Started(Renderer),
    Info(Value),
    Frame(ColorImage, [usize; 2], [usize; 2]),
    Stopped,
}
pub struct Live {
    child: Option<Renderer>,
    tx: SyncSender<Value>,
    rx: Receiver<Update>,
    texture: Option<TextureHandle>,
    size: (u32, u32, f32),
    active: bool,
    focused: bool,
    pointer: u8,
    inside: bool,
    held: std::collections::HashMap<Key, (String, String)>,
    icon: CursorIcon,
    link: String,
    tip: String,
    dialog: Option<widgets::Dialog>,
    text_requested: bool,
    pub open_tab: Option<String>,
    scale_factor: f32,
    pub failed: bool,
    pub loading: bool,
    pub back: bool,
    pub forward: bool,
}
// An unopened tab can close before the process starts. Owning the child in the
// channel message guarantees it is also stopped if the receiver disappears.
struct Renderer {
    process: Option<Child>,
    #[cfg(windows)]
    _job: std::os::windows::io::OwnedHandle,
}
impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
pub fn executable() -> Option<PathBuf> {
    #[cfg(test)]
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    #[cfg(not(test))]
    let dir = std::env::current_exe().ok()?.parent()?.to_owned();
    let bin = dir
        .join("web")
        .join(format!("flight-web{}", std::env::consts::EXE_SUFFIX));
    bin.is_file().then_some(bin)
}
impl Live {
    pub fn open(c: &Context, url: &str) -> Option<Self> {
        let bin = executable()?;
        let mut cmd = Command::new(&bin);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let dir = bin.parent()?;
        cmd.current_dir(dir)
            .arg(url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        cmd.env_clear();
        for key in [
            "PATH",
            "SystemRoot",
            "WINDIR",
            "USERPROFILE",
            "HOMEDRIVE",
            "HOMEPATH",
            "LOCALAPPDATA",
            "APPDATA",
            "PROGRAMDATA",
            "PROGRAMFILES",
            "TEMP",
            "TMP",
            "TMPDIR",
            "HOME",
            "LANG",
            "LC_ALL",
            "LC_CTYPE",
            "TZ",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XAUTHORITY",
            "XDG_RUNTIME_DIR",
            "XDG_CONFIG_HOME",
            "XDG_DATA_DIRS",
            "XDG_CACHE_HOME",
            "DBUS_SESSION_BUS_ADDRESS",
            "PULSE_SERVER",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
            "FONTCONFIG_PATH",
            "FONTCONFIG_FILE",
            "GST_PLUGIN_SYSTEM_PATH_1_0",
            "GST_PLUGIN_PATH_1_0",
        ] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        #[cfg(windows)]
        cmd.arg("--managed");
        if dir.join("bin").is_dir() {
            let path = std::env::var_os("PATH").unwrap_or_default();
            cmd.env(
                "PATH",
                std::env::join_paths(
                    std::iter::once(dir.join("bin")).chain(std::env::split_paths(&path)),
                )
                .ok()?,
            );
            cmd.env("GST_PLUGIN_SYSTEM_PATH_1_0", dir.join("lib/gstreamer-1.0"));
        }
        let (tx, commands) = mpsc::sync_channel::<Value>(256);
        // Keep at most one frame queued while the next frame is being read.
        // Never drop a patch, since later patches depend on its pixels.
        let (updates, rx) = mpsc::sync_channel(1);
        let frame_tx = tx.clone();
        let ctx = c.clone();
        std::thread::spawn(move || {
            let Ok(mut child) = cmd.spawn() else {
                let _ = updates.send(Update::Stopped);
                ctx.request_repaint();
                return;
            };
            let mut input = child.stdin.take().expect("piped renderer input");
            #[cfg(windows)]
            let job = match crate::job::attach(&child) {
                Ok(job) if writeln!(input, "start").is_ok() => job,
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = updates.send(Update::Stopped);
                    ctx.request_repaint();
                    return;
                }
            };
            let mut output = BufReader::new(child.stdout.take().expect("piped renderer output"));
            if updates
                .send(Update::Started(Renderer {
                    process: Some(child),
                    #[cfg(windows)]
                    _job: job,
                }))
                .is_err()
            {
                return;
            }
            ctx.request_repaint();
            std::thread::spawn(move || {
                for cmd in commands {
                    if writeln!(input, "{cmd}").is_err() {
                        break;
                    }
                }
            });
            loop {
                let mut s = String::new();
                if !matches!(output.read_line(&mut s),Ok(n) if n>0) {
                    break;
                }
                let Some(s) = s.strip_prefix("FLIGHT ") else {
                    continue;
                };
                let Ok(v) = serde_json::from_str::<Value>(s) else {
                    continue;
                };
                let update = if let (Some(w), Some(h)) = (v["width"].as_u64(), v["height"].as_u64())
                {
                    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
                        break;
                    }
                    let x = v["x"].as_u64().unwrap_or(0);
                    let width = v["fullWidth"].as_u64().unwrap_or(w);
                    if width > 4096 || x > width || w > width - x {
                        break;
                    }
                    let y = v["y"].as_u64().unwrap_or(0);
                    let full = v["fullHeight"].as_u64().unwrap_or(h);
                    if full > 4096 || y > full || h > full - y {
                        break;
                    }
                    let mut pixels = vec![Color32::TRANSPARENT; (w * h) as usize];
                    if output
                        .read_exact(bytemuck::cast_slice_mut(&mut pixels))
                        .is_err()
                    {
                        break;
                    }
                    // Read directly into texture storage. Only translucent pixels need conversion.
                    for px in &mut pixels {
                        if px.a() != 255 {
                            *px = Color32::from_rgba_unmultiplied(px.r(), px.g(), px.b(), px.a())
                        }
                    }
                    Update::Frame(
                        ColorImage {
                            size: [w as usize, h as usize],
                            pixels,
                        },
                        [x as usize, y as usize],
                        [width as usize, full as usize],
                    )
                } else {
                    Update::Info(v)
                };

                let frame = matches!(update, Update::Frame(..));
                if updates.send(update).is_err() {
                    return;
                }
                ctx.request_repaint();
                // Let Servo prepare the next frame during texture upload.
                if frame && frame_tx.send(json!({"cmd":"ack"})).is_err() {
                    break;
                }
            }
            let _ = updates.send(Update::Stopped);
            ctx.request_repaint();
        });
        Some(Self {
            child: None,
            tx,
            rx,
            texture: None,
            size: (0, 0, 0.),
            active: true,
            focused: false,
            pointer: 0,
            inside: false,
            held: Default::default(),
            icon: CursorIcon::Default,
            link: String::new(),
            tip: String::new(),
            dialog: None,
            text_requested: false,
            open_tab: None,
            scale_factor: 1.,
            failed: false,
            loading: true,
            back: false,
            forward: false,
        })
    }
    pub fn send(&self, v: Value) {
        let _ = self.tx.try_send(v);
    }
    pub fn page_text(&mut self, visible: bool) {
        if !visible {
            self.text_requested = false
        } else if !self.text_requested && !self.loading && !self.failed {
            self.text_requested = self.tx.try_send(json!({"cmd":"text"})).is_ok()
        }
    }
    fn release_keys(&mut self) {
        for (_, (key, code)) in std::mem::take(&mut self.held) {
            self.send(json!({"cmd":"key","text":true,"key":key,"code":code,"down":false}));
        }
    }
    fn leave(&mut self) {
        if self.inside {
            self.action("leave");
            self.inside = false;
        }
        self.icon = CursorIcon::Default;
        self.link.clear();
        self.tip.clear();
    }
    pub fn zoom(&mut self, factor: f32) {
        self.scale_factor = if factor == 0. {
            1.
        } else {
            (self.scale_factor * factor).clamp(0.4, 3.)
        };
        self.send(json!({"cmd":"zoom","factor":self.scale_factor}));
    }
    pub fn action(&self, cmd: &str) {
        self.send(json!({"cmd":cmd}));
    }
    pub fn tick(
        &mut self,
        c: &Context,
        active: bool,
        bar: &mut String,
        current: &mut String,
        page: &mut Page,
        error: &mut String,
    ) {
        if !self.held.is_empty() && (!active || !c.input(|i| i.focused) || c.wants_keyboard_input())
        {
            self.release_keys();
        }
        if !active {
            self.focused = false;
            self.pointer = 0;
        }
        if self.active != active {
            if !active {
                self.leave();
                self.texture = None;
            }
            if self
                .tx
                .try_send(json!({"cmd":"active","on":active}))
                .is_ok()
            {
                self.active = active
            } else if !self.failed {
                c.request_repaint()
            }
        }
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Update::Started(process) => self.child = Some(process),
                Update::Stopped => {
                    self.child = None;
                    self.failed = true;
                    self.loading = false;
                    *error = "Web process stopped. Select Reader or reload.".into()
                }
                Update::Info(v) => {
                    if v["dialog"].is_string() {
                        self.dialog = Some(widgets::Dialog::new(v));
                        continue;
                    }
                    if self
                        .dialog
                        .as_ref()
                        .is_some_and(|d| d.serial() == &v["dismiss"])
                    {
                        self.dialog = None;
                    }
                    if let Some(s) = v["cursor"].as_str() {
                        self.icon = widgets::cursor(s)
                    }
                    if let Some(s) = v["link"].as_str() {
                        self.link = s.to_owned()
                    }
                    if let Some(s) = v["tip"].as_str() {
                        self.tip = s.to_owned()
                    }
                    if let Some(url) = v["url"].as_str().and_then(web) {
                        let u = url.to_string();
                        if *bar == *current || !c.wants_keyboard_input() {
                            *bar = u.clone()
                        }
                        *current = u;
                    }
                    if let Some(t) = v["title"].as_str() {
                        page.title = t.chars().take(200).collect()
                    }
                    if let Some(s) = v["status"].as_str() {
                        self.loading = !matches!(s, "Complete" | "Finished");
                        self.text_requested = false;
                        if self.loading {
                            self.link.clear();
                            self.tip.clear();
                            self.icon = CursorIcon::Default;
                            page.rows.clear();
                        }
                    }
                    if let Some(s) = v["text"].as_str() {
                        page.rows = vec![(s.chars().take(6000).collect(), None, false)]
                    }
                    if v["back"].is_boolean() {
                        self.back = v["back"] == true;
                        self.forward = v["forward"] == true;
                    }
                    if let Some(s) = v["error"].as_str() {
                        *error = s.into();
                        self.failed = true;
                        self.loading = false
                    }
                }
                Update::Frame(frame, pos, full) => {
                    if active {
                        if frame.size != full {
                            if let Some(t) = &mut self.texture
                                && t.size() == full
                            {
                                t.set_partial(pos, frame, TextureOptions::LINEAR);
                            }
                        } else if let Some(t) = &mut self.texture {
                            t.set(frame, TextureOptions::LINEAR)
                        } else {
                            self.texture =
                                Some(c.load_texture("Flight web", frame, TextureOptions::LINEAR))
                        }
                    }
                }
            }
        }
    }
    pub fn show(&mut self, u: &mut Ui) {
        let (rect, r) = u.allocate_exact_size(u.available_size(), Sense::click_and_drag());
        let scale = u
            .ctx()
            .pixels_per_point()
            .min(4.)
            .min(4096. / rect.width().max(rect.height()));
        let size = (
            (rect.width() * scale).round() as u32,
            (rect.height() * scale).round() as u32,
            scale,
        );
        if self.size != size {
            if self
                .tx
                .try_send(json!({"cmd":"size","w":size.0,"h":size.1,"scale":scale,"bands":true,"patches":true}))
                .is_ok()
            {
                self.size = size;
            } else if !self.failed {
                u.ctx().request_repaint();
            }
        }
        if let Some(t) = &self.texture {
            u.painter().image(
                t.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            u.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Opening page…",
                FontId::proportional(17.),
                FG,
            );
        }
        if self.dialog.is_some() {
            self.release_keys();
        }
        if let Some(dialog) = &mut self.dialog {
            if let Some(reply) = dialog.show(
                u.ctx(),
                self.child
                    .as_ref()
                    .and_then(|r| r.process.as_ref())
                    .map_or(0, Child::id),
            ) && self.tx.try_send(reply).is_ok()
            {
                self.dialog = None;
            }
            self.pointer = 0;
            return;
        }
        let over = r.hovered() || self.pointer != 0;
        if over {
            let icon = if self.icon == CursorIcon::Default && !self.link.is_empty() {
                CursorIcon::PointingHand
            } else {
                self.icon
            };
            if r.hovered() {
                u.ctx().set_cursor_icon(icon);
            }
            if !self.tip.is_empty() {
                r.clone().on_hover_text(&self.tip);
            }
            if !self.link.is_empty() {
                let p = u.painter().with_clip_rect(rect);
                let label = p.layout_no_wrap(
                    self.link
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(180)
                        .collect(),
                    FontId::proportional(12.),
                    FG,
                );
                let bottom = if r.hover_pos().is_some_and(|pt| pt.y > rect.bottom() - 30.) {
                    rect.top() + 26.
                } else {
                    rect.bottom()
                };
                let bg = Rect::from_min_size(
                    pos2(rect.left(), bottom - 26.),
                    vec2(label.size().x + 20., 26.),
                );
                p.rect_filled(bg, 5, BAR);
                p.galley(bg.min + vec2(10., 5.), label, FG);
            }
        } else {
            self.leave()
        }
        let local = |p: Pos2| (p - rect.min) * scale;
        let mut events = u.input(|i| i.events.clone()).into_iter().peekable();
        if over
            && !self.inside
            && let Some(pos) = r.hover_pos()
        {
            let pt = local(pos);
            self.send(json!({"cmd":"move","x":pt.x,"y":pt.y}));
            self.inside = true
        }
        while let Some(e) = events.next() {
            if self.pointer == 0
                && matches!(e, Event::PointerMoved(_))
                && matches!(events.peek(), Some(Event::PointerMoved(_)))
            {
                continue;
            }
            match e {
                Event::PointerMoved(p) if (over && rect.contains(p)) || self.pointer != 0 => {
                    let p = local(p);
                    self.send(json!({"cmd":"move","x":p.x,"y":p.y}));
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => {
                    if rect.contains(pos) {
                        if matches!(button, PointerButton::Extra1 | PointerButton::Extra2) {
                            if pressed {
                                self.action(if button == PointerButton::Extra1 {
                                    "back"
                                } else {
                                    "forward"
                                })
                            }
                            continue;
                        }
                        if (button == PointerButton::Middle
                            || (modifiers.command && button == PointerButton::Primary))
                            && self.pointer == 0
                            && let Some(url) = web(&self.link)
                        {
                            if pressed {
                                self.open_tab = Some(url.to_string())
                            }
                            continue;
                        }
                    }
                    if pressed {
                        self.focused = rect.contains(pos);
                        if !self.focused {
                            self.release_keys();
                        }
                        self.send(json!({"cmd":"focus","on":self.focused}));
                    }
                    if rect.contains(pos) || self.pointer != 0 {
                        let mask = 1u8 << (button as u8);
                        if pressed {
                            self.pointer |= mask;
                        } else {
                            self.pointer &= !mask;
                        }
                        let p = local(pos);
                        self.send(json!({"cmd":"button","down":pressed,"middle":button==PointerButton::Middle,"right":button==PointerButton::Secondary,"x":p.x,"y":p.y}));
                    }
                }
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } if r.hovered() => {
                    if modifiers.command {
                        self.zoom(if delta.y > 0. { 1.1 } else { 1. / 1.1 });
                        continue;
                    }
                    let p = local(r.hover_pos().unwrap_or(rect.center()));
                    let d = delta
                        * match unit {
                            MouseWheelUnit::Point => 1.,
                            MouseWheelUnit::Line => 44.,
                            MouseWheelUnit::Page => rect.height(),
                        };
                    self.send(json!({"cmd":"wheel","x":p.x,"y":p.y,"dx":d.x,"dy":d.y}));
                }
                Event::Paste(s) if self.focused && !u.ctx().wants_keyboard_input() => {
                    self.send(
                        json!({"cmd":"paste","text":s.chars().take(65536).collect::<String>()}),
                    );
                }
                Event::Text(s) if self.focused && !u.ctx().wants_keyboard_input() => {
                    for ch in s.chars().take(48) {
                        for down in [true, false] {
                            self.send(
                                json!({"cmd":"key","text":true,"key":ch.to_string(),"down":down}),
                            );
                        }
                    }
                }
                Event::Key {
                    key,
                    pressed,
                    modifiers,
                    physical_key,
                    repeat,
                } if self.focused && !u.ctx().wants_keyboard_input() => {
                    let physical = physical_key.unwrap_or(key);
                    if !pressed && let Some((text, code)) = self.held.remove(&physical) {
                        self.send(json!({"cmd":"key","text":true,"key":text,"code":code,"down":false,"shift":modifiers.shift}));
                        continue;
                    }
                    // winit delivers printable keys as a Key event followed by Text.
                    // Keep composed text intact and release on the physical key-up.
                    if pressed
                        && !modifiers.command
                        && let Some(Event::Text(text)) = events.peek()
                        && text.chars().count() == 1
                        && let Some(code) = widgets::physical_code(physical)
                    {
                        let text = text.clone();
                        events.next();
                        self.held.insert(physical, (text.clone(), code.clone()));
                        self.send(json!({"cmd":"key","text":true,"key":text,"code":code,"down":true,"repeat":repeat,"shift":modifiers.shift}));
                        continue;
                    }
                    if matches!(
                        key,
                        Key::Enter
                            | Key::Backspace
                            | Key::Delete
                            | Key::Tab
                            | Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::ArrowUp
                            | Key::ArrowDown
                            | Key::Home
                            | Key::End
                            | Key::Escape
                            | Key::PageUp
                            | Key::PageDown
                    ) {
                        self.send(json!({"cmd":"key","key":format!("{key:?}"),"down":pressed,"shift":modifiers.shift,"ctrl":modifiers.ctrl,"repeat":repeat}));
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires staged Flight web engine and graphics session"]
fn desktop_cursor_feedback() {
    use std::{
        net::TcpListener,
        time::{Duration, Instant},
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let ctx = Context::default();
    let mut live = Live::open(&ctx, &url).expect("staged web engine");
    let page=b"<!doctype html><style>body{margin:0}a,input,div{display:block;width:300px;height:70px;box-sizing:border-box}</style><a href='/test'>Open</a><input><div style='cursor:crosshair'></div><div style='cursor:grab'></div>";
    let _server = std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0; 2048];
            let _ = stream.read(&mut buf);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                page.len()
            );
            let _ = stream.write_all(page);
        }
    });
    let mut bar = url.clone();
    let mut current = url;
    let mut doc = Page::default();
    let mut error = String::new();
    for (y, expected) in [
        (24., CursorIcon::PointingHand),
        (90., CursorIcon::Text),
        (170., CursorIcon::Crosshair),
        (240., CursorIcon::Grab),
        (380., CursorIcon::Default),
    ] {
        let start = Instant::now();
        loop {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
                events: vec![Event::PointerMoved(pos2(24., y))],
                ..Default::default()
            };
            let output = ctx.run(raw, |ctx| {
                live.tick(ctx, true, &mut bar, &mut current, &mut doc, &mut error);
                CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |u| live.show(u));
            });
            assert!(error.is_empty(), "{error}");
            if output.platform_output.cursor_icon == expected {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "wanted {expected:?}, received {:?} at {y}",
                output.platform_output.cursor_icon
            );
            std::thread::sleep(Duration::from_millis(15))
        }
    }
}
