use super::*;
pub const BAR: Color32 = Color32::from_rgb(43, 46, 54);
pub const BG: Color32 = Color32::from_rgb(22, 24, 30);
pub const BLUE: Color32 = Color32::from_rgb(151, 193, 255);
pub const FG: Color32 = Color32::from_rgb(228, 231, 239);
pub fn logo(p: &Painter, o: Pos2, r: f32) {
    let pt = |x: f32, y: f32| o + vec2(x, y) * r;
    let triangle = |a, b, c, color| {
        p.add(Shape::convex_polygon(vec![a, b, c], color, Stroke::NONE));
    };
    triangle(pt(-1., -0.10), pt(0.93, -0.88), pt(-0.34, 0.20), BLUE);
    triangle(
        pt(-0.20, 0.34),
        pt(0.93, -0.88),
        pt(0.38, 0.94),
        Color32::from_rgb(152, 145, 255),
    );
    triangle(
        pt(-0.20, 0.34),
        pt(0.03, 0.58),
        pt(-0.27, 0.83),
        Color32::from_rgb(104, 110, 224),
    );
}
fn toggle(c: &Context) {
    c.send_viewport_cmd(ViewportCommand::Maximized(
        !c.input(|i| i.viewport().maximized.unwrap_or(false)),
    ))
}
fn resize(c: &Context) {
    if cfg!(target_os = "macos") || c.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(p) = c.pointer_hover_pos() else {
        return;
    };
    let r = c.screen_rect();
    use ResizeDirection::*;
    let (icon, dir) = match (
        p.x < 5.,
        p.y < 5.,
        p.x > r.right() - 5.,
        p.y > r.bottom() - 5.,
    ) {
        (true, true, ..) => (CursorIcon::ResizeNwSe, NorthWest),
        (_, true, true, _) => (CursorIcon::ResizeNeSw, NorthEast),
        (true, _, _, true) => (CursorIcon::ResizeNeSw, SouthWest),
        (_, _, true, true) => (CursorIcon::ResizeNwSe, SouthEast),
        (true, ..) => (CursorIcon::ResizeHorizontal, West),
        (_, _, true, _) => (CursorIcon::ResizeHorizontal, East),
        (_, true, ..) => (CursorIcon::ResizeVertical, North),
        (_, _, _, true) => (CursorIcon::ResizeVertical, South),
        _ => return,
    };
    c.set_cursor_icon(icon);
    if c.input(|i| i.pointer.primary_pressed()) {
        c.send_viewport_cmd(ViewportCommand::BeginResize(dir))
    }
}
fn control(u: &mut Ui, rect: Rect, label: &str, tip: &str) -> bool {
    let b = u
        .interact(rect, u.id().with(tip), Sense::click())
        .on_hover_text(tip);
    if b.hovered() {
        u.painter().rect_filled(
            rect,
            5,
            if tip == "Close window" {
                Color32::from_rgb(185, 48, 68)
            } else {
                Color32::from_white_alpha(26)
            },
        );
    }
    u.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(18.),
        FG,
    );
    b.clicked()
}
impl Flight {
    pub fn strip(&mut self, c: &Context, new: &mut bool, close: &mut Option<usize>) {
        resize(c);
        TopBottomPanel::top("strip")
            .exact_height(44.)
            .frame(Frame::NONE.fill(BG))
            .show(c, |u| {
                let r = u.max_rect();
                let mac = cfg!(target_os = "macos");
                let left = if mac { 86. } else { 10. };
                let right = r.right() - if mac { 8. } else { 142. };
                if !mac {
                    for (j, (s, t)) in [
                        ("−", "Minimize"),
                        ("□", "Maximize or restore"),
                        ("×", "Close window"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        if control(
                            u,
                            Rect::from_min_size(pos2(right + j as f32 * 46., 4.), vec2(46., 36.)),
                            s,
                            t,
                        ) {
                            match j {
                                0 => c.send_viewport_cmd(ViewportCommand::Minimized(true)),
                                1 => toggle(c),
                                _ => c.send_viewport_cmd(ViewportCommand::Close),
                            }
                        }
                    }
                }
                let avail = right - left - 98.;
                let count = self.tabs.len();
                let cap = ((avail / 110.) as usize).max(1);
                let first = (self.i + 1).saturating_sub(cap);
                let w = (avail / count.min(cap) as f32).min(246.);
                let mut x = left;
                let mut moved = None;
                for (j, t) in self.tabs.iter().enumerate().skip(first).take(cap) {
                    let a = Rect::from_min_size(pos2(x, 6.), vec2(w, 38.));
                    let on = j == self.i;
                    let body = Rect::from_min_max(a.min, a.max - vec2(30., 0.));
                    let b = u.interact(body, Id::new(("tab", j)), Sense::click_and_drag());
                    let loading = t.busy.is_some() || t.live.as_ref().is_some_and(|l| l.loading);
                    let title = if loading && t.page.title.is_empty() {
                        "Loading…"
                    } else if !t.error.is_empty() {
                        "Can't open page"
                    } else if t.page.title.is_empty() {
                        "New tab"
                    } else {
                        t.page.title.trim()
                    };
                    let p = u.painter();
                    if on || b.hovered() {
                        p.rect_filled(
                            a,
                            CornerRadius {
                                nw: 12,
                                ne: 12,
                                sw: 0,
                                se: 0,
                            },
                            if on { BAR } else { Color32::from_gray(52) },
                        );
                    } else if j + 1 != self.i {
                        p.vline(
                            a.right(),
                            16.0..=33.,
                            Stroke::new(1_f32, Color32::from_gray(70)),
                        );
                    }
                    if on {
                        for (edge, sign) in [(a.left(), -1.), (a.right(), 1.)] {
                            let center = pos2(edge + sign * 9., a.bottom() - 9.);
                            for i in 0..12 {
                                let arc = |step: i32| {
                                    let theta = std::f32::consts::FRAC_PI_2 * step as f32 / 12.;
                                    center + vec2(-sign * theta.cos(), theta.sin()) * 9.
                                };
                                p.add(Shape::convex_polygon(
                                    vec![pos2(edge, a.bottom()), arc(i), arc(i + 1)],
                                    BAR,
                                    Stroke::NONE,
                                ));
                            }
                        }
                    }
                    let icon = pos2(x + 20., 25.);
                    if loading {
                        let theta = c.input(|i| i.time as f32 * 5.);
                        p.add(Shape::line(
                            (0..24)
                                .map(|k| icon + Vec2::angled(theta + k as f32 * 0.2) * 7.)
                                .collect(),
                            Stroke::new(2_f32, BLUE),
                        ));
                        c.request_repaint_after(std::time::Duration::from_millis(33));
                    } else {
                        logo(p, icon, 10.);
                    }
                    let text = p.layout(
                        title.into(),
                        FontId::proportional(13.),
                        if on { FG } else { Color32::from_gray(180) },
                        f32::INFINITY,
                    );
                    p.with_clip_rect(body).galley(
                        pos2(x + 37., 25. - text.size().y / 2.),
                        text,
                        FG,
                    );
                    if b.clicked() {
                        self.i = j
                    }
                    if b.dragged()
                        && let Some(pt) = b.interact_pointer_pos()
                    {
                        let k = first + ((pt.x - left) / w).floor().max(0.) as usize;
                        if k < count && k != j {
                            moved = Some((j, k))
                        }
                    }
                    if b.middle_clicked()
                        || u.push_id(j, |u| {
                            control(
                                u,
                                Rect::from_center_size(pos2(a.right() - 17., 25.), vec2(23., 23.)),
                                "×",
                                "Close tab",
                            )
                        })
                        .inner
                    {
                        *close = Some(j)
                    }
                    b.on_hover_text(title);
                    x += w;
                }
                if let Some((j, k)) = moved {
                    let t = self.tabs.remove(j);
                    self.tabs.insert(k, t);
                    self.i = k
                }
                if control(
                    u,
                    Rect::from_min_size(pos2(x + 4., 9.), vec2(31., 31.)),
                    "+",
                    "New tab",
                ) {
                    *new = true
                }
                if count > cap {
                    if control(
                        u,
                        Rect::from_min_size(pos2(x + 36., 9.), vec2(22., 31.)),
                        "‹",
                        "Previous tab",
                    ) {
                        self.i = (self.i + count - 1) % count
                    }
                    if control(
                        u,
                        Rect::from_min_size(pos2(x + 58., 9.), vec2(22., 31.)),
                        "›",
                        "Next tab",
                    ) {
                        self.i = (self.i + 1) % count
                    }
                }
                let drag = u.interact(
                    Rect::from_min_max(
                        pos2(x + if count > cap { 81. } else { 36. }, 5.),
                        pos2(right, 44.),
                    ),
                    Id::new("drag"),
                    Sense::click_and_drag(),
                );
                if drag.double_clicked() {
                    toggle(c)
                } else if drag.drag_started() {
                    c.send_viewport_cmd(ViewportCommand::StartDrag)
                }
            });
    }
}
pub fn arrow(u: &mut Ui, enabled: bool, sign: f32) -> Response {
    let b = u.add_enabled(
        enabled,
        Button::new("").min_size(vec2(32., 32.)).frame(false),
    );
    let p = u.painter();
    let o = b.rect.center();
    if b.hovered() {
        p.circle_filled(o, 15., Color32::from_white_alpha(20));
    }
    let ink = Stroke::new(1.6_f32, if enabled { FG } else { Color32::from_gray(130) });
    let tip = o + vec2(sign * 7., 0.);
    p.line_segment([tip, o - vec2(sign * 7., 0.)], ink);
    p.line_segment([tip, o + vec2(0., 7.)], ink);
    p.line_segment([tip, o - vec2(0., 7.)], ink);
    b.on_hover_text(if sign < 0. { "Back" } else { "Forward" })
}

pub fn reload(u: &mut Ui) -> Response {
    let (r, b) = u.allocate_exact_size(vec2(32., 33.), Sense::click());
    let p = u.painter();
    let o = r.center();
    if b.hovered() {
        p.circle_filled(o, 15., Color32::from_white_alpha(20));
    }
    let stroke = Stroke::new(1.6_f32, FG);
    p.add(Shape::line(
        (0..32)
            .map(|k| o + Vec2::angled(0.26 + k as f32 * 0.17) * 7.)
            .collect(),
        stroke,
    ));
    p.add(Shape::line(
        vec![o + vec2(0., -4.), o + vec2(6., -4.), o + vec2(6., -10.)],
        stroke,
    ));
    b.on_hover_text("Reload")
}
