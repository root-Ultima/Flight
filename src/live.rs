use super::*;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, SyncSender},
};

enum Update {
    Info(Value),
    Frame(ColorImage, usize, usize),
    Stopped,
}
pub struct Live {
    child: Child,
    tx: SyncSender<Value>,
    rx: Receiver<Update>,
    texture: Option<TextureHandle>,
    size: (u32, u32, f32),
    active: bool,
    focused: bool,
    pointer: bool,
    ack_pending: bool,
    scale_factor: f32,
    pub failed: bool,
    pub loading: bool,
    pub back: bool,
    pub forward: bool,
}
impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub fn executable() -> Option<PathBuf> {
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
        for (key, _) in std::env::vars_os() {
            let name = key.to_string_lossy().to_uppercase();
            if name.contains("TOKEN")
                || name.contains("SECRET")
                || name.contains("PASSWORD")
                || name.contains("API_KEY")
            {
                cmd.env_remove(key);
            }
        }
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
        let mut child = cmd.spawn().ok()?;
        let mut input = child.stdin.take()?;
        let mut output = BufReader::new(child.stdout.take()?);
        let (tx, commands) = mpsc::sync_channel::<Value>(256);
        std::thread::spawn(move || {
            for cmd in commands {
                if writeln!(input, "{cmd}").is_err() {
                    break;
                }
            }
        });
        let (updates, rx) = mpsc::sync_channel(32);
        let ctx = c.clone();

        std::thread::spawn(move || {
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
                    let y = v["y"].as_u64().unwrap_or(0);
                    let full = v["fullHeight"].as_u64().unwrap_or(h);
                    if full > 4096 || y > full || h > full - y {
                        break;
                    }
                    let mut data = vec![0; (w * h * 4) as usize];
                    if output.read_exact(&mut data).is_err() {
                        break;
                    }
                    Update::Frame(
                        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &data),
                        y as usize,
                        full as usize,
                    )
                } else {
                    Update::Info(v)
                };

                if updates.send(update).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            let _ = updates.send(Update::Stopped);
            ctx.request_repaint();
        });
        Some(Self {
            child,
            tx,
            rx,
            texture: None,
            size: (0, 0, 0.),
            active: true,
            focused: false,
            pointer: false,
            ack_pending: false,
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
        if !active {
            self.focused = false;
            self.pointer = false;
        }
        if self.active != active {
            self.active = active;
            self.send(json!({"cmd":"active","on":active}));
        }
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Update::Stopped => {
                    self.failed = true;
                    self.loading = false;
                    *error = "Web process stopped. Select Reader or reload.".into()
                }
                Update::Info(v) => {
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
                Update::Frame(frame, y, full) => {
                    if active {
                        if frame.size[1] != full {
                            if let Some(t) = &mut self.texture
                                && t.size() == [frame.size[0], full]
                            {
                                t.set_partial([0, y], frame, TextureOptions::LINEAR);
                            }
                        } else if let Some(t) = &mut self.texture {
                            t.set(frame, TextureOptions::LINEAR)
                        } else {
                            self.texture =
                                Some(c.load_texture("Flight web", frame, TextureOptions::LINEAR))
                        }
                    }
                    self.ack_pending = true
                }
            }
        }
        if self.ack_pending {
            self.ack_pending = matches!(
                self.tx.try_send(json!({"cmd":"ack"})),
                Err(mpsc::TrySendError::Full(_))
            );
            if self.ack_pending {
                c.request_repaint();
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
                .try_send(json!({"cmd":"size","w":size.0,"h":size.1,"scale":scale,"bands":true}))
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
        let local = |p: Pos2| (p - rect.min) * scale;
        for e in u.input(|i| i.events.clone()) {
            match e {
                Event::PointerMoved(p) if rect.contains(p) || self.pointer => {
                    let p = local(p);
                    self.send(json!({"cmd":"move","x":p.x,"y":p.y}));
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => {
                    if pressed {
                        self.focused = rect.contains(pos);
                        self.send(json!({"cmd":"focus","on":self.focused}));
                    }
                    if rect.contains(pos) || self.pointer {
                        self.pointer = pressed;
                        let p = local(pos);
                        self.send(json!({"cmd":"button","down":pressed,"right":button==PointerButton::Secondary,"x":p.x,"y":p.y}));
                    }
                }
                Event::MouseWheel { unit, delta, .. } if r.hovered() => {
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
                    ..
                } if self.focused && !u.ctx().wants_keyboard_input() => {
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
                        self.send(json!({"cmd":"key","key":format!("{key:?}"),"down":pressed,"shift":modifiers.shift,"ctrl":modifiers.ctrl}));
                    }
                }
                _ => {}
            }
        }
    }
}
