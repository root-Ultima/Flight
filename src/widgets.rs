use super::*;
use serde_json::{Value, json};

pub fn cursor(name: &str) -> CursorIcon {
    use CursorIcon::*;
    match name {
        "Pointer" => PointingHand,
        "None" => None,
        "ContextMenu" => ContextMenu,
        "Help" => Help,
        "Progress" => Progress,
        "Wait" => Wait,
        "Cell" => Cell,
        "Crosshair" => Crosshair,
        "Text" => Text,
        "VerticalText" => VerticalText,
        "Alias" => Alias,
        "Copy" => Copy,
        "Move" => Move,
        "NoDrop" => NoDrop,
        "NotAllowed" => NotAllowed,
        "Grab" => Grab,
        "Grabbing" => Grabbing,
        "AllScroll" => AllScroll,
        "EResize" => ResizeEast,
        "NResize" => ResizeNorth,
        "NeResize" => ResizeNorthEast,
        "NwResize" => ResizeNorthWest,
        "SResize" => ResizeSouth,
        "SeResize" => ResizeSouthEast,
        "SwResize" => ResizeSouthWest,
        "WResize" => ResizeWest,
        "EwResize" => ResizeHorizontal,
        "NsResize" => ResizeVertical,
        "NeswResize" => ResizeNeSw,
        "NwseResize" => ResizeNwSe,
        "ColResize" => ResizeColumn,
        "RowResize" => ResizeRow,
        "ZoomIn" => ZoomIn,
        "ZoomOut" => ZoomOut,
        _ => Default,
    }
}

pub struct Dialog {
    msg: Value,
    selected: Vec<u64>,
    text: String,
    first: bool,
}
impl Dialog {
    pub fn new(msg: Value) -> Self {
        let selected = msg["selected"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        let text = msg["value"].as_str().unwrap_or_default().to_owned();
        Self {
            msg,
            selected,
            text,
            first: true,
        }
    }
    pub fn serial(&self) -> &Value {
        &self.msg["serial"]
    }
    pub fn show(&mut self, ctx: &Context, tab: u32) -> Option<Value> {
        let mut done = None;
        let kind = self.msg["dialog"].as_str().unwrap_or_default();
        let prompt = kind == "prompt";
        let response =
            Modal::new(Id::new(("site dialog", tab, self.serial().as_u64()))).show(ctx, |u| {
                u.set_width(360.);
                u.small(format!(
                    "Website dialog  ·  {}",
                    self.msg["origin"].as_str().unwrap_or("Unknown origin")
                ));
                u.separator();
                if kind == "select" {
                    let multiple = self.msg["multiple"] == true;
                    u.heading(if multiple {
                        "Choose options"
                    } else {
                        "Choose an option"
                    });
                    if let Some(rows) = self.msg["options"].as_array() {
                        ScrollArea::vertical()
                            .max_height((ctx.screen_rect().height() * 0.5).min(340.))
                            .show_rows(u, 24., rows.len(), |u, range| {
                                for i in range {
                                    let row = &rows[i];
                                    let label = row["label"].as_str().unwrap_or_default();
                                    let Some(id) = row["id"].as_u64() else {
                                        u.add_sized(
                                            [u.available_width(), 24.],
                                            Label::new(RichText::new(label).strong()).truncate(),
                                        );
                                        continue;
                                    };
                                    let chosen = self.selected.contains(&id);
                                    let r = u.add_enabled(
                                        row["disabled"] != true,
                                        Button::new(label)
                                            .truncate()
                                            .selected(chosen)
                                            .min_size(vec2(u.available_width(), 24.)),
                                    );
                                    if r.clicked() {
                                        if !multiple {
                                            self.selected = vec![id];
                                            done = Some(true)
                                        } else if chosen {
                                            self.selected.retain(|n| *n != id)
                                        } else {
                                            self.selected.push(id)
                                        }
                                    }
                                }
                            });
                    }
                } else {
                    ScrollArea::vertical().max_height(160.).show(u, |u| {
                        u.label(self.msg["message"].as_str().unwrap_or_default());
                    });
                    if prompt {
                        let input = u
                            .add(TextEdit::singleline(&mut self.text).desired_width(f32::INFINITY));
                        if self.first {
                            input.request_focus()
                        }
                        if input.lost_focus() && u.input(|i| i.key_pressed(Key::Enter)) {
                            done = Some(true)
                        }
                    }
                }
                u.separator();
                u.horizontal(|u| {
                    if kind != "alert" && u.button("Cancel").clicked() {
                        done = Some(false)
                    }
                    if u.button("OK").clicked() {
                        done = Some(true)
                    }
                });
            });
        self.first = false;
        if response.should_close() {
            done = Some(false)
        }
        done.map(|accept|json!({"cmd":"resolve","serial":self.serial(),"accept":accept,"value":self.text,"selected":self.selected}))
    }
}

pub fn physical_code(k: Key) -> Option<String> {
    let name = k.name();
    if k == Key::Space {
        return Some("Space".into());
    }
    match name.as_bytes() {
        [b'A'..=b'Z'] => Some(format!("Key{name}")),
        [b'0'..=b'9'] => Some(format!("Digit{name}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_cursors() {
        assert_eq!(physical_code(Key::A).as_deref(), Some("KeyA"));
        assert_eq!(physical_code(Key::Space).as_deref(), Some("Space"));
        assert_eq!(cursor("Pointer"), CursorIcon::PointingHand);
        assert_eq!(cursor("Text"), CursorIcon::Text);
        assert_eq!(cursor("NwseResize"), CursorIcon::ResizeNwSe);
        assert_eq!(cursor("Grab"), CursorIcon::Grab);
        assert_eq!(cursor("unknown"), CursorIcon::Default);
    }
}
