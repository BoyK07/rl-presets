//! "Advanced: all stored values": the raw property tree and ini lines of a tab.

use std::collections::HashMap;

use eframe::egui::{self, RichText, Ui};

use super::theme::*;
use crate::presets::TabData;
use crate::save::codec::{Array, Prop, StructBody, Value};
use crate::save::tabs::{PresetObject, Tab};

pub fn advanced(ui: &mut Ui, edits: &mut HashMap<String, String>, changed: &mut bool, preset_id: &str, tab: Tab, data: &mut TabData) {
    let skip_ini_editor = tab == Tab::Input;
    egui::CollapsingHeader::new(RichText::new("Advanced: all stored values").color(MUTED).size(14.0)).id_salt(format!("adv/{preset_id}/{tab:?}")).show(ui, |ui| {
        ui.add_space(4.0);
        for (oi, obj) in data.objects.iter_mut().enumerate() {
            object_tree(ui, edits, changed, &format!("{preset_id}/{tab:?}/{oi}"), obj);
        }
        if let (Some(lines), false) = (&mut data.ini, skip_ini_editor) {
            ui.label(RichText::new(tab.ini().map(|s| format!("{} [{}]", s.file, s.section)).unwrap_or_default()).color(MUTED));
            ini_editor(ui, changed, lines, &format!("{preset_id}/{tab:?}/adv"));
        }
    });
}

fn object_tree(ui: &mut Ui, edits: &mut HashMap<String, String>, changed: &mut bool, key: &str, obj: &mut PresetObject) {
    ui.label(RichText::new(&obj.suffix).color(MUTED).size(12.0));
    egui::Grid::new(format!("grid/{key}")).num_columns(2).spacing([16.0, 6.0]).striped(true).show(ui, |ui| {
        draw_props(ui, edits, changed, key, "", &mut obj.props);
    });
    ui.add_space(10.0);
}

fn draw_props(ui: &mut Ui, edits: &mut HashMap<String, String>, changed: &mut bool, key: &str, prefix: &str, props: &mut [Prop]) {
    for p in props.iter_mut() {
        let label = if p.index != 0 { format!("{prefix}{}[{}]", p.name, p.index) } else { format!("{prefix}{}", p.name) };
        let k = format!("{key}/{label}");
        if let Value::Struct { body: StructBody::Props(inner), .. } = &mut p.value {
            draw_props(ui, edits, changed, key, &format!("{label}."), inner);
            continue;
        }
        ui.label(RichText::new(&label).size(13.0));
        let before = *changed;
        match &mut p.value {
            Value::Bool(b) => {
                if ui.checkbox(b, "").changed() {
                    *changed = true;
                }
            }
            Value::Int(v) => {
                if let Some(n) = edit_text(ui, edits, &k, v.to_string(), |s| s.trim().parse::<i32>().ok()) {
                    *v = n;
                    *changed = true;
                }
            }
            Value::QWord(v) => {
                if let Some(n) = edit_text(ui, edits, &k, v.to_string(), |s| s.trim().parse::<u64>().ok()) {
                    *v = n;
                    *changed = true;
                }
            }
            Value::Float(v) => {
                if let Some(n) = edit_text(ui, edits, &k, v.to_string(), |s| s.trim().parse::<f32>().ok().filter(|f| f.is_finite())) {
                    *v = n;
                    *changed = true;
                }
            }
            Value::Str(Some(s)) | Value::Name(Some(s)) => {
                if let Some(n) = edit_text(ui, edits, &k, s.clone(), |t| Some(t.to_string())) {
                    *s = n;
                    *changed = true;
                }
            }
            Value::Str(None) | Value::Name(None) => {
                ui.label(muted("(null)"));
            }
            Value::Byte { enum_name, byte, text } => {
                if enum_name == "None" {
                    if let Some(n) = edit_text(ui, edits, &k, byte.to_string(), |s| s.trim().parse::<u8>().ok()) {
                        *byte = n;
                        *changed = true;
                    }
                } else if let Some(t) = text {
                    ui.label(RichText::new(t.as_str()).monospace());
                }
            }
            Value::Object(i) => {
                ui.label(muted(format!("object #{i}")));
            }
            Value::Struct { body: StructBody::Raw(b), .. } => {
                ui.label(muted(format!("raw, {} bytes", b.len())));
            }
            Value::Struct { .. } => {}
            Value::Array(a) => draw_array(ui, &k, a),
        }
        if *changed && !before {
            p.size = None;
        }
        ui.end_row();
    }
}

fn edit_text<T>(ui: &mut Ui, edits: &mut HashMap<String, String>, key: &str, shown: String, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    let buf = edits.entry(key.to_string()).or_insert(shown);
    let valid = parse(buf).is_some();
    let mut te = egui::TextEdit::singleline(buf).desired_width(180.0);
    if !valid {
        te = te.text_color(DANGER);
    }
    let r = ui.add(te);
    if r.changed() {
        return parse(buf);
    }
    None
}

fn draw_array(ui: &mut Ui, key: &str, a: &mut Array) {
    if a.is_empty() {
        ui.label(muted("[] (empty)"));
        return;
    }
    egui::CollapsingHeader::new(format!("{} items (view only)", a.len())).id_salt(key).show(ui, |ui| match a {
        Array::Int(v) => {
            ui.monospace(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
        }
        Array::Byte(v) => {
            ui.monospace(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
        }
        Array::QWord(v) => {
            ui.monospace(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
        }
        Array::Str(v) => {
            for s in v {
                ui.monospace(s.as_deref().unwrap_or("(null)"));
            }
        }
        Array::Struct(items) => {
            for (i, props) in items.iter().take(400).enumerate() {
                ui.monospace(format!("{i}: {}", summarize(props)));
            }
        }
        Array::StructClass(items) => {
            for (i, (class, props)) in items.iter().take(400).enumerate() {
                ui.monospace(format!("{i}: {class} {}", summarize(props)));
            }
        }
        Array::Raw { bytes, .. } => {
            ui.label(format!("raw, {} bytes", bytes.len()));
        }
        Array::Empty => {}
    });
}

fn summarize(props: &[Prop]) -> String {
    props.iter().map(|p| format!("{}={}", p.name, short(&p.value))).collect::<Vec<_>>().join(", ")
}

fn short(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Int(i) | Value::Object(i) => i.to_string(),
        Value::QWord(q) => q.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Str(s) | Value::Name(s) => s.clone().unwrap_or_default(),
        Value::Byte { enum_name, byte, text } => {
            if enum_name == "None" {
                byte.to_string()
            } else {
                text.clone().unwrap_or_default()
            }
        }
        Value::Struct { body: StructBody::Props(p), .. } => format!("{{{}}}", summarize(p)),
        Value::Struct { .. } => "raw".into(),
        Value::Array(a) => format!("[{} items]", a.len()),
    }
}

/// Line editor for an ini section.
pub fn ini_editor(ui: &mut Ui, changed: &mut bool, lines: &mut [String], key: &str) {
    ui.label(small_muted(format!("{} lines. Edit a line directly; applying replaces only this section of the file.", lines.len())));
    ui.add_space(4.0);
    let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + 14.0;
    egui::ScrollArea::vertical().id_salt(format!("ini/{key}")).max_height(320.0).auto_shrink([false, true]).show_rows(ui, row_h, lines.len(), |ui, range| {
        for i in range {
            let r = ui.add(egui::TextEdit::singleline(&mut lines[i]).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            if r.changed() {
                *changed = true;
            }
        }
    });
}
