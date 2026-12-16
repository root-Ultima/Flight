use super::*;
use std::cell::RefCell;
use web::{
    EmbedderControl as Control, EmbedderControlId, SelectElementOptionOrOptgroup as Entry,
    SimpleDialog as Dialog,
};

#[derive(Default)]
pub struct Controls {
    pending: RefCell<Option<Control>>,
    serial: Cell<u64>,
    tooltip: Cell<Option<EmbedderControlId>>,
}

fn option(o: &web::SelectElementOption) -> Value {
    json!({"id":o.id,"label":o.label.chars().take(300).collect::<String>(),"disabled":o.is_disabled})
}

impl Controls {
    pub fn show(&self, view: WebView, control: Control) {
        let serial = self.serial.get() + 1;
        let mut info = match &control {
            Control::Tooltip(t) => {
                self.tooltip.set(Some(t.id));
                send(json!({"tip":t.text.chars().take(512).collect::<String>()}));
                return;
            }
            Control::SimpleDialog(dialog) => {
                let (kind, value) = match dialog {
                    Dialog::Alert(_) => ("alert", ""),
                    Dialog::Confirm(_) => ("confirm", ""),
                    Dialog::Prompt(p) => ("prompt", p.current_value()),
                };
                json!({"dialog":kind,"message":dialog.message().chars().take(4096).collect::<String>(),"value":value.chars().take(8192).collect::<String>()})
            }
            Control::SelectElement(s) => {
                let mut options = vec![];
                for entry in s.options() {
                    match entry {
                        Entry::Option(o) => options.push(option(o)),
                        Entry::Optgroup {
                            label,
                            options: group,
                        } => {
                            options.push(json!({"label":label.chars().take(300).collect::<String>(),"disabled":true}));
                            options.extend(group.iter().take(4096 - options.len()).map(option));
                        }
                    }
                    if options.len() >= 4096 {
                        break;
                    }
                }
                json!({"dialog":"select","options":options,"selected":s.selected_options(),"multiple":s.allow_select_multiple()})
            }
            _ => return,
        };
        info["serial"] = json!(serial);
        info["origin"] = json!(view.url().map(|u| u.origin().ascii_serialization()));
        self.serial.set(serial);
        self.pending.replace(Some(control));
        send(info)
    }
    pub fn hide(&self, id: EmbedderControlId) {
        if self.tooltip.get() == Some(id) {
            self.tooltip.set(None);
            send(json!({"tip":""}));
        }
        if self.pending.borrow().as_ref().is_some_and(|c| c.id() == id) {
            self.pending.take();
            send(json!({"dismiss":self.serial.get()}))
        }
    }
    pub fn resolve(&self, v: &Value) {
        if v["serial"].as_u64() != Some(self.serial.get()) {
            return;
        }
        let accept = v["accept"] == true;
        match self.pending.take() {
            Some(Control::SimpleDialog(mut d)) => {
                if !accept {
                    d.dismiss();
                    return;
                }
                if let Dialog::Prompt(p) = &mut d {
                    p.set_current_value(v["value"].as_str().unwrap_or_default());
                }
                d.confirm()
            }
            Some(Control::SelectElement(mut s)) if accept => {
                let selected = v["selected"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_u64)
                    .map(|i| i as usize)
                    .collect();
                s.select(selected);
                s.submit();
            }
            _ => {}
        }
    }
}
