//! Friendly settings form for one tab of a preset, the way the game shows it.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, vec2, Align, Layout, Margin, RichText, Sense, Ui};
use egui_phosphor::regular as ph;

use super::labels::{self, Ctl, Info};
use super::theme::*;
use super::widgets;
use crate::presets::TabData;
use crate::save::codec::{Prop, Value};
use crate::save::tabs::{PresetObject, Tab};
use crate::schema;

const LABEL_W: f32 = 250.0;
const DEFAULT_TAIL: f32 = 184.0;
const ROW_H: f32 = 44.0;

pub struct Form<'a> {
    pub preset_id: &'a str,
    pub edits: &'a mut HashMap<String, String>,
    pub adding: &'a mut HashSet<String>,
    pub changed: &'a mut bool,
}

/// Renders every group of a tab. Returns nothing; edits are written into `data`.
pub fn tab_form(ui: &mut Ui, form: &mut Form, tab: Tab, data: &mut TabData) {
    if tab.is_global() {
        widgets::banner(ui, widgets::Tone::Info, "These settings live in a file shared by all accounts on this PC.", |_| {});
        ui.add_space(12.0);
    }

    if tab == Tab::Chat {
        let n: usize = data
            .objects
            .iter()
            .flat_map(|o| o.props.iter())
            .filter_map(|p| match &p.value {
                Value::Array(a) => Some(a.len()),
                _ => None,
            })
            .sum();
        widgets::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(6.0);
            ui.label(bold("Quick chat bindings", 15.0));
            ui.label(muted(format!("{n} bindings are stored in this preset. They are copied as a whole when you apply it, and can be inspected under Advanced below.")));
            ui.add_space(6.0);
        });
        ui.add_space(12.0);
    }

    // group order = first appearance, across all objects of the tab
    let mut groups: Vec<(&'static str, Vec<(usize, &'static Info)>)> = Vec::new();
    for (oi, obj) in data.objects.iter().enumerate() {
        for info in labels::SETTINGS.iter().filter(|i| i.obj == obj.suffix) {
            let present = schema::exists(&obj.props, &path_of(info));
            let known = schema::entries().iter().any(|e| e.obj == info.obj && e.label() == info.path);
            if !present && !known {
                continue;
            }
            match groups.iter_mut().find(|(g, _)| *g == info.group) {
                Some((_, rows)) => rows.push((oi, info)),
                None => groups.push((info.group, vec![(oi, info)])),
            }
        }
    }

    const ORDER: [&str; 4] = ["Sensitivity", "Deadzones", "Vibration", "Other"];
    groups.sort_by_key(|(g, _)| ORDER.iter().position(|o| o == g).map_or(0, |i| i + 1));
    for (name, rows) in groups {
        ui.label(bold(name, 15.0));
        ui.add_space(2.0);
        egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1.0, BORDER)).corner_radius(egui::CornerRadius::same(R_CARD)).inner_margin(Margin::symmetric(16, 0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let n = rows.len();
            for (i, (oi, info)) in rows.into_iter().enumerate() {
                let obj = &mut data.objects[oi];
                setting_row(ui, form, obj, info, i + 1 < n);
            }
        });
        ui.add_space(18.0);
    }
}

fn path_of(info: &Info) -> Vec<String> {
    info.path.split('.').map(str::to_string).collect()
}

/// One label + control row. Wide panes put the control right of the label, narrow ones below it.
fn setting_row(ui: &mut Ui, form: &mut Form, obj: &mut PresetObject, info: &'static Info, divider: bool) {
    let path = path_of(info);
    let key = format!("{}/{}/{}", form.preset_id, info.obj, info.path);
    let wide = ui.available_width() >= 430.0;
    let label_w = (ui.available_width() * 0.36).clamp(200.0, LABEL_W);
    ui.spacing_mut().slider_width = (ui.available_width() - label_w - 20.0 - DEFAULT_TAIL).clamp(90.0, 220.0);
    let top = ui.cursor().top();
    let left = ui.cursor().left();
    let width = ui.available_width();

    let present = schema::exists(&obj.props, &path);
    let mut body = |ui: &mut Ui, form: &mut Form| {
        if present {
            if let Some(prop) = schema::get_mut(&mut obj.props, &path) {
                value_control(ui, form, &key, info, prop);
            }
        } else {
            default_control(ui, form, &key, obj, info);
        }
    };

    if wide {
        ui.allocate_ui_with_layout(vec2(width, ROW_H), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_height(ROW_H);
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.allocate_ui_with_layout(vec2(label_w, ROW_H), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(label_w);
                ui.add(egui::Label::new(RichText::new(info.label).color(if present { TEXT } else { MUTED })).truncate()).on_hover_text(info.label);
            });
            body(ui, form);
        });
    } else {
        ui.add_space(8.0);
        ui.label(RichText::new(info.label).color(if present { TEXT } else { MUTED }));
        ui.add_space(4.0);
        ui.horizontal(|ui| body(ui, form));
        ui.add_space(8.0);
    }
    if divider {
        let y = ui.cursor().top();
        let _ = top;
        ui.painter().hline(left..=left + width, y, egui::Stroke::new(1.0, alpha(BORDER, 150)));
    }
}

fn value_control(ui: &mut Ui, form: &mut Form, key: &str, info: &Info, prop: &mut Prop) {
    let mut touched = false;
    match (&mut prop.value, info.ctl) {
        (Value::Float(v), Ctl::Slider { min, max, step, decimals }) => {
            let mut x = *v;
            let r = ui.add(egui::Slider::new(&mut x, min..=max).step_by(step as f64).max_decimals(decimals).clamping(egui::SliderClamping::Never));
            if r.changed() {
                *v = x;
                touched = true;
            }
        }
        (Value::Float(v), Ctl::Percent) => {
            let mut pct = (*v as f64 * 100.0).round();
            let r = ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%").max_decimals(0).clamping(egui::SliderClamping::Never));
            if r.changed() {
                *v = (pct / 100.0) as f32;
                touched = true;
            }
        }
        (Value::Float(v), _) => {
            let r = ui.add(egui::DragValue::new(v).speed(0.01).max_decimals(3).min_size(vec2(80.0, 28.0)));
            touched = r.changed();
        }
        (Value::Int(v), Ctl::Slider { min, max, .. }) => {
            let r = ui.add(egui::Slider::new(v, min as i32..=max as i32).clamping(egui::SliderClamping::Never));
            touched = r.changed();
        }
        (Value::Int(v), _) => {
            let r = ui.add(egui::DragValue::new(v).speed(1.0).min_size(vec2(80.0, 28.0)));
            touched = r.changed();
        }
        (Value::Bool(b), _) => {
            touched = widgets::toggle(ui, b).changed();
        }
        (Value::Byte { enum_name, text: Some(t), .. }, _) if enum_name != "None" => {
            let options = labels::enum_options(enum_name);
            let mut cur = t.clone();
            egui::ComboBox::from_id_salt(key).selected_text(labels::enum_label(&cur)).width(200.0).show_ui(ui, |ui| {
                for o in options.iter().copied().chain((!options.contains(&t.as_str())).then_some(t.as_str())) {
                    ui.selectable_value(&mut cur, o.to_string(), labels::enum_label(o));
                }
            });
            if cur != *t {
                *t = cur;
                touched = true;
            }
        }
        (Value::Str(Some(s)) | Value::Name(Some(s)), _) => {
            let r = ui.add(egui::TextEdit::singleline(s).desired_width(200.0).margin(Margin::symmetric(8, 6)));
            touched = r.changed();
        }
        _ => {
            ui.label(muted("Not editable here, see Advanced."));
        }
    }
    if touched {
        prop.size = None;
        *form.changed = true;
    }
}

/// Greyed row for a property the preset does not store (the game uses its own default).
fn default_control(ui: &mut Ui, form: &mut Form, key: &str, obj: &mut PresetObject, info: &'static Info) {
    let Some(entry) = schema::entries().iter().find(|e| e.obj == info.obj && e.label() == info.path) else { return };
    let setting = form.adding.contains(key);
    if !setting {
        if matches!(info.ctl, Ctl::Slider { .. } | Ctl::Percent) {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.spacing().slider_width, 20.0), Sense::hover());
            ui.painter().rect_filled(egui::Rect::from_center_size(rect.center(), vec2(ui.spacing().slider_width, 5.0)), egui::CornerRadius::same(3), alpha(BORDER, 140));
        }
        widgets::pill(ui, "Game default");
        if ui.add(egui::Button::new(RichText::new("Set value").color(ACCENT_HOVER)).frame(false)).on_hover_text("Store an explicit value in this preset").clicked() {
            form.adding.insert(key.to_string());
        }
        return;
    }

    let mut chosen: Option<Value> = None;
    let mut cancel = false;
    match entry.kind.as_str() {
        "bool" => {
            ui.label(muted("Choose:"));
            if widgets::secondary(ui, None, "Off").clicked() {
                chosen = Some(Value::Bool(false));
            }
            if widgets::secondary(ui, None, "On").clicked() {
                chosen = Some(Value::Bool(true));
            }
        }
        "enum" => {
            let options = entry.enum_name.as_deref().map(labels::enum_options).unwrap_or(&[]);
            egui::ComboBox::from_id_salt(format!("add/{key}")).selected_text("Choose...").width(200.0).show_ui(ui, |ui| {
                for o in options {
                    if ui.selectable_label(false, labels::enum_label(o)).clicked() {
                        chosen = schema::parse_value(entry, o);
                    }
                }
            });
        }
        _ => {
            let buf = form.edits.entry(format!("add/{key}")).or_default();
            let hint = match info.ctl {
                Ctl::Slider { min, max, .. } => format!("{min} to {max}"),
                Ctl::Percent => "0 to 100 %".to_string(),
                _ => entry.kind.clone(),
            };
            let percent = matches!(info.ctl, Ctl::Percent);
            let parse = |t: &str| -> Option<Value> {
                if percent {
                    let n: f32 = t.trim().trim_end_matches('%').trim().parse().ok().filter(|f: &f32| f.is_finite())?;
                    Some(Value::Float(n / 100.0))
                } else {
                    schema::parse_value(entry, t)
                }
            };
            let valid = buf.is_empty() || parse(buf).is_some();
            let mut te = egui::TextEdit::singleline(buf).desired_width(110.0).hint_text(hint).margin(Margin::symmetric(8, 6));
            if !valid {
                te = te.text_color(DANGER);
            }
            ui.add(te);
            let parsed = parse(buf);
            if ui.add_enabled_ui(parsed.is_some(), |ui| widgets::primary(ui, None, "Set")).inner.clicked() {
                chosen = parsed;
            }
        }
    }
    if widgets::icon_button(ui, ph::X, "Cancel").clicked() {
        cancel = true;
    }
    if let Some(v) = chosen {
        schema::insert(&mut obj.props, entry, v);
        form.adding.remove(key);
        form.edits.remove(&format!("add/{key}"));
        *form.changed = true;
    } else if cancel {
        form.adding.remove(key);
        form.edits.remove(&format!("add/{key}"));
    }
}
