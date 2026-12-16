use crate::engine::{Result, web};
use anyrender::ImageRenderer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{Document, DocumentConfig};
use blitz_html::HtmlDocument;
use blitz_traits::{
    net::{NetHandler, NetProvider, Request},
    shell::{ColorScheme, Viewport},
    time::Timestamp,
};
use eframe::egui::*;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use ureq::ResponseExt;
type Job = (String, Box<dyn NetHandler>);
struct Assets {
    send: mpsc::Sender<Job>,
    count: AtomicUsize,
    alive: Arc<AtomicBool>,
}
impl NetProvider for Assets {
    fn fetch(&self, _: usize, r: Request, h: Box<dyn NetHandler>) {
        let url = r.url.to_string();
        if self.count.fetch_add(1, Ordering::Relaxed) >= 240 || r.method.as_str() != "GET" {
            h.error(url, "Resource limit".into());
            return;
        }
        let _ = self.send.send((url, h));
    }
}
fn read(agent: &ureq::Agent, s: &str) -> Result<(String, Vec<u8>)> {
    if s.starts_with("data:") && s.len() < 8_000_000 {
        let (v, _) = data_url::DataUrl::process(s)
            .map_err(|_| "Invalid data URL")?
            .decode_to_vec()
            .map_err(|_| "Invalid encoding")?;
        return Ok((s.to_owned(), v));
    }
    let url = web(s).ok_or("Unsupported URL")?;
    let mut r = agent.get(url.as_str()).call()?;
    Ok((
        r.get_uri().to_string(),
        r.body_mut().with_config().limit(12_000_000).read_to_vec()?,
    ))
}
impl Drop for Assets {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release)
    }
}
pub struct View {
    doc: HtmlDocument,
    dirty: Arc<AtomicBool>,
    size: (u32, u32, f32),
    start: Instant,
    texture: Option<TextureHandle>,
    renderer: Option<VelloCpuImageRenderer>,
}
impl View {
    pub fn new(ctx: &Context, base: &str, html: &str) -> Self {
        let dirty = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicBool::new(true));
        let (send, rx) = mpsc::channel::<Job>();
        let recv = Arc::new(Mutex::new(rx));
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(14)))
            .build()
            .new_agent();
        for _ in 0..4 {
            let (agent, recv, dirty, c, alive) = (
                agent.clone(),
                recv.clone(),
                dirty.clone(),
                ctx.clone(),
                alive.clone(),
            );
            std::thread::spawn(move || {
                while alive.load(Ordering::Acquire) {
                    let job = recv.lock().unwrap().recv();
                    let Ok((url, h)) = job else { break };
                    match read(&agent, &url) {
                        Ok((s, v)) => h.bytes(s, v.into()),
                        Err(e) => h.error(url, e.to_string()),
                    }
                    if !dirty.swap(true, Ordering::AcqRel) {
                        c.request_repaint_after(Duration::from_millis(50));
                    }
                }
            });
        }
        let doc = HtmlDocument::from_html(
            html,
            DocumentConfig {
                base_url: Some(base.into()),
                viewport: Some(Viewport::new(1024, 768, 1., ColorScheme::Dark)),
                net_provider: Some(Arc::new(Assets {
                    send,
                    count: AtomicUsize::new(0),
                    alive,
                })),
                ..Default::default()
            },
        );
        Self {
            doc,
            dirty,
            size: (0, 0, 0.),
            start: Instant::now(),
            texture: None,
            renderer: None,
        }
    }
    fn pixels(&mut self, w: u32, h: u32, scale: f32) -> Vec<u8> {
        self.doc.handle_messages();
        if self.size != (w, h, scale) {
            self.size = (w, h, scale);
            self.doc
                .set_viewport(Viewport::new(w, h, scale, ColorScheme::Dark));
            self.renderer = Some(VelloCpuImageRenderer::new(w, h));
        }
        self.doc
            .resolve_and_settle(Timestamp::from_duration(self.start.elapsed()), None);
        let mut pixels = vec![];
        self.renderer.as_mut().unwrap().render_to_vec(
            |scene| blitz_paint::paint_scene(scene, &mut self.doc, scale as f64, w, h, 0, 0),
            &mut pixels,
        );
        pixels
    }
    fn link(&self, x: f32, y: f32) -> Option<String> {
        let mut id = self.doc.element_from_point(x, y)?;
        loop {
            let n = self.doc.get_node(id)?;
            if let Some(s) = n.data.downcast_element().and_then(|e| {
                e.attrs
                    .iter()
                    .find(|a| &*a.name.local == "href")
                    .map(|a| a.value.as_str())
            }) {
                return web(self.doc.base_url().join(s).ok()?.as_str()).map(Into::into);
            }
            id = n.parent?;
        }
    }
    pub fn show(&mut self, u: &mut Ui) -> Option<String> {
        let (rect, r) = u.allocate_exact_size(u.available_size(), Sense::click());
        let scale = u
            .ctx()
            .pixels_per_point()
            .min(4096. / rect.width().max(rect.height()));
        let w = (rect.width() * scale).round().max(1.) as u32;
        let h = (rect.height() * scale).round().max(1.) as u32;
        let scroll = if r.hovered() {
            u.input(|i| i.smooth_scroll_delta)
        } else {
            Vec2::ZERO
        };
        let moved = scroll != Vec2::ZERO
            && self
                .doc
                .scroll_viewport_by_has_changed(scroll.x as f64, scroll.y as f64);
        if self.dirty.swap(false, Ordering::AcqRel) || self.size != (w, h, scale) || moved {
            let pixels = self.pixels(w, h, scale);
            let image = ColorImage::from_rgba_premultiplied([w as usize, h as usize], &pixels);
            if let Some(t) = self.texture.as_mut() {
                t.set(image, TextureOptions::LINEAR)
            } else {
                self.texture = Some(u.ctx().load_texture("web", image, TextureOptions::LINEAR))
            }
        }
        u.painter().rect_filled(rect, 0, Color32::WHITE);
        u.painter().image(
            self.texture.as_ref()?.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        let p = r.hover_pos()? - rect.min;
        let url = self.link(p.x, p.y)?;
        r.clone()
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(&url);
        r.clicked().then_some(url)
    }
}
#[test]
fn painted_page() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut s, _) = server.accept().unwrap();
            let mut buf = [0; 2048];
            s.read(&mut buf).unwrap();
            let (mime, body) = if buf.starts_with(b"GET /style.css ") {
                (
                    "text/css",
                    b"body {margin:0;background:#123456} img {width:50px;height:50px}".to_vec(),
                )
            } else {
                let mut png = std::io::Cursor::new(vec![]);
                image::RgbImage::from_pixel(3, 3, image::Rgb([240, 20, 80]))
                    .write_to(&mut png, image::ImageFormat::Png)
                    .unwrap();
                ("image/png", png.into_inner())
            };
            write!(s,"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
            s.write_all(&body).unwrap();
        }
    });
    let mut v = View::new(
        &Context::default(),
        &base,
        "<!doctype html><link rel=stylesheet href='/style.css'><a href='/next'><img src='/photo.png'></a>",
    );
    for _ in 0..80 {
        let p = v.pixels(160, 120, 1.);
        let pixel = |i: usize| &p[i * 4..i * 4 + 3];
        if pixel(160 * 25 + 25) == [240, 20, 80] && pixel(160 * 90 + 90) == [18, 52, 86] {
            assert_eq!(v.link(20., 20.), Some(format!("{base}next")));
            return;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    panic!("External CSS or PNG was not painted")
}
#[cfg(test)]
mod lab {
    use super::*;
    use std::time::Instant;
    #[test]
    #[ignore = "public network probe, run through tools/check.py"]
    fn public_site() {
        let name = std::env::var("FLIGHT_CASE").unwrap();
        let (url, expected, requires_js) = match name.as_str() {
            "example" => ("https://example.com/", "Example Domain", false),
            "rust" => ("https://rust-lang.org/", "Rust", false),
            "wikipedia" => (
                "https://en.wikipedia.org/wiki/Rust_(programming_language)",
                "Rust",
                false,
            ),
            "search" => (
                "https://www.youtube.com/results?search_query=rust+language",
                "YouTube",
                false,
            ),
            "youtube" => ("https://www.youtube.com/", "YouTube", true),
            "discord" => ("https://discord.com/app", "Discord", true),
            "three" => ("https://threejs.org/examples/", "three.js", true),
            _ => panic!("Unknown site"),
        };
        let start = Instant::now();
        let (base, page) = crate::engine::fetch(url).unwrap();
        let fetch = start.elapsed().as_millis();
        let mut v = View::new(&Context::default(), &base, &page.html);
        let mut px = v.pixels(1280, 720, 1.);
        let first = start.elapsed().as_millis() - fetch;
        let mut paints = 1;
        let until = Instant::now() + Duration::from_millis(2000);
        while Instant::now() < until {
            if v.dirty.swap(false, Ordering::AcqRel) {
                px = v.pixels(1280, 720, 1.);
                paints += 1
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let varied = px.chunks_exact(4).filter(|p| *p != &px[..4]).count();
        let mut times = vec![];
        for _ in 0..20 {
            let t = Instant::now();
            v.doc.scroll_viewport_by(0., -48.);
            std::hint::black_box(v.pixels(1280, 720, 1.));
            times.push(t.elapsed().as_micros());
        }
        times.sort();
        let title = page.title.to_lowercase().contains(&expected.to_lowercase());
        let links = page
            .rows
            .iter()
            .filter(|r| r.1.as_deref().is_some_and(|s| s.contains("/watch?v=")))
            .count();
        let ok = title && varied > 100 && !page.rows.is_empty() && (name != "search" || links > 0);
        println!(
            "METRIC {}",
            serde_json::json!({"case":name,"video_links":links,"fetch_ms":fetch,"first_render_ms":first,"paints":paints,"forced_p95_us":times[18],"html_bytes":page.html.len(),"rows":page.rows.len(),"changed_pixels":varied,"title_ok":title,"status":if requires_js{"unsupported"}else if ok{"static-pass"}else{"failed"}})
        );
        assert!(ok && !requires_js, "Site acceptance incomplete");
    }
}
