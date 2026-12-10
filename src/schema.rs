//! Known scalar properties per settings object, so the editor can offer properties that a
//! preset omits because they were at their game default.

use serde::Deserialize;

use crate::save::codec::{Prop, StructBody, Value};

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub obj: String,
    pub path: Vec<String>,
    pub structs: Vec<String>,
    pub kind: String,
    #[serde(default, rename = "enum")]
    pub enum_name: Option<String>,
}

impl Entry {
    pub fn label(&self) -> String {
        self.path.join(".")
    }
}

pub fn entries() -> &'static [Entry] {
    static CELL: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    CELL.get_or_init(|| serde_json::from_str(include_str!("schema.json")).expect("schema.json is valid"))
}

/// Splits `Name[2]` into (`Name`, 2).
fn split_index(seg: &str) -> (&str, i32) {
    if let Some(stripped) = seg.strip_suffix(']') {
        if let Some((n, i)) = stripped.rsplit_once('[') {
            if let Ok(i) = i.parse() {
                return (n, i);
            }
        }
    }
    (seg, 0)
}

fn find<'a>(props: &'a [Prop], seg: &str) -> Option<&'a Prop> {
    let (n, i) = split_index(seg);
    props.iter().find(|p| p.name == n && p.index == i)
}

fn find_mut<'a>(props: &'a mut [Prop], seg: &str) -> Option<&'a mut Prop> {
    let (n, i) = split_index(seg);
    props.iter_mut().find(|p| p.name == n && p.index == i)
}

/// Mutable access to the property at `path`, descending through structs.
pub fn get_mut<'a>(props: &'a mut [Prop], path: &[String]) -> Option<&'a mut Prop> {
    let (first, rest) = path.split_first()?;
    let p = find_mut(props, first)?;
    if rest.is_empty() {
        return Some(p);
    }
    match &mut p.value {
        Value::Struct { body: StructBody::Props(inner), .. } => get_mut(inner, rest),
        _ => None,
    }
}

pub fn exists(props: &[Prop], path: &[String]) -> bool {
    let Some((first, rest)) = path.split_first() else { return true };
    match find(props, first) {
        None => false,
        Some(p) if rest.is_empty() => {
            let _ = p;
            true
        }
        Some(Prop { value: Value::Struct { body: StructBody::Props(inner), .. }, .. }) => exists(inner, rest),
        Some(_) => true,
    }
}

/// Parses user text into the value type of `entry`.
pub fn parse_value(entry: &Entry, text: &str) -> Option<Value> {
    let t = text.trim();
    Some(match entry.kind.as_str() {
        "bool" => Value::Bool(match t.to_ascii_lowercase().as_str() {
            "true" | "1" => true,
            "false" | "0" => false,
            _ => return None,
        }),
        "int" => Value::Int(t.parse().ok()?),
        "qword" => Value::QWord(t.parse().ok()?),
        "float" => Value::Float(t.parse().ok().filter(|f: &f32| f.is_finite())?),
        "str" => Value::Str(Some(text.to_string())),
        "name" => Value::Name(Some(text.to_string())),
        "byte" => Value::Byte { enum_name: "None".into(), byte: t.parse().ok()?, text: None },
        "enum" if !t.is_empty() => Value::Byte { enum_name: entry.enum_name.clone()?, byte: 0, text: Some(t.to_string()) },
        _ => return None,
    })
}

/// Inserts a new property at `entry.path`, creating the enclosing structs when absent.
pub fn insert(props: &mut Vec<Prop>, entry: &Entry, value: Value) {
    insert_at(props, &entry.path, &entry.structs, value);
}

fn insert_at(props: &mut Vec<Prop>, path: &[String], structs: &[String], value: Value) {
    let (first, rest) = path.split_first().expect("non-empty path");
    let (name, index) = split_index(first);
    if rest.is_empty() {
        props.push(Prop { name: name.to_string(), index, size: None, value });
        return;
    }
    let pos = match props.iter().position(|p| p.name == name && p.index == index) {
        Some(i) => i,
        None => {
            props.push(Prop {
                name: name.to_string(),
                index,
                size: None,
                value: Value::Struct { name: structs[0].clone(), body: StructBody::Props(Vec::new()) },
            });
            props.len() - 1
        }
    };
    if let Value::Struct { body: StructBody::Props(inner), .. } = &mut props[pos].value {
        insert_at(inner, rest, &structs[1..], value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_loads_and_inserts_nested() {
        let e = entries().iter().find(|e| e.obj == "ProfileCameraSave_TA" && e.path == ["Camera", "FOV"]).expect("camera fov");
        let mut props = Vec::new();
        assert!(!exists(&props, &e.path));
        insert(&mut props, e, parse_value(e, "110").unwrap());
        assert!(exists(&props, &e.path));
        assert!(parse_value(e, "abc").is_none());
    }
}
