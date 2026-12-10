use serde::{Deserialize, Serialize};

use super::codec::{Array, Prop, Save, StructBody, Value};
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    Camera,
    Audio,
    Gameplay,
    Controls,
    Chat,
    Video,
    Input,
}

pub const ALL_TABS: [Tab; 7] = [Tab::Camera, Tab::Audio, Tab::Gameplay, Tab::Controls, Tab::Chat, Tab::Video, Tab::Input];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Exactly one object of this type exists in the save.
    Unique,
    /// Reached through the primary profile's SaveObjects list.
    Profile,
}

#[derive(Debug, Clone, Copy)]
pub struct TabSource {
    pub suffix: &'static str,
    pub scope: Scope,
}

#[derive(Debug, Clone, Copy)]
pub struct IniSource {
    pub file: &'static str,
    pub section: &'static str,
}

macro_rules! src {
    ($suffix:expr, $scope:expr) => {
        TabSource { suffix: $suffix, scope: $scope }
    };
}

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Tab::Camera => "Camera",
            Tab::Audio => "Audio",
            Tab::Gameplay => "Gameplay",
            Tab::Controls => "Controls",
            Tab::Chat => "Quick chat",
            Tab::Video => "Video",
            Tab::Input => "Mouse & keybinds (ini)",
        }
    }

    pub fn objects(self) -> &'static [TabSource] {
        match self {
            Tab::Camera => &[src!("ProfileCameraSave_TA", Scope::Profile)],
            Tab::Audio => &[src!("SoundSettingsSave_TA", Scope::Unique)],
            Tab::Gameplay => &[src!("GameplaySettingsSave_TA", Scope::Unique), src!("ProfileGameplaySave_TA", Scope::Profile)],
            Tab::Controls => &[
                src!("ProfileControlsSave_TA", Scope::Profile),
                src!("ProfileGamepadSave_TA", Scope::Profile),
                src!("ProfilePCSave_TA", Scope::Profile),
            ],
            Tab::Chat => &[src!("ProfileQuickChatSave_TA", Scope::Profile)],
            Tab::Video => &[src!("VideoSettingsSavePC_TA", Scope::Unique)],
            Tab::Input => &[],
        }
    }

    pub fn ini(self) -> Option<IniSource> {
        match self {
            Tab::Video => Some(IniSource { file: "TASystemSettings.ini", section: "SystemSettings" }),
            Tab::Input => Some(IniSource { file: "TAInput.ini", section: "TAGame.PlayerInput_TA" }),
            _ => None,
        }
    }

    pub fn is_global(self) -> bool {
        self.ini().is_some()
    }
}

fn type_matches(type_name: &str, suffix: &str) -> bool {
    type_name.rsplit('.').next() == Some(suffix)
}

/// Indices of the objects of `src` in `save`; the primary profile is the first Profile_TA.
pub fn locate(save: &Save, src: &TabSource) -> Vec<usize> {
    match src.scope {
        Scope::Unique => save.objects.iter().enumerate().filter(|(_, o)| type_matches(&o.type_name, src.suffix)).map(|(i, _)| i).collect(),
        Scope::Profile => {
            let Some(profile) = save.objects.iter().find(|o| type_matches(&o.type_name, "Profile_TA")) else {
                return Vec::new();
            };
            let refs = profile.props.iter().find_map(|p| match (&p.name[..], &p.value) {
                ("SaveObjects", Value::Array(Array::Int(v))) => Some(v.as_slice()),
                _ => None,
            });
            refs.unwrap_or(&[])
                .iter()
                .filter_map(|&i| usize::try_from(i).ok())
                .filter(|&i| save.objects.get(i).is_some_and(|o| type_matches(&o.type_name, src.suffix)))
                .collect()
        }
    }
}

/// Name of the primary profile (first Profile_TA).
pub fn profile_name(save: &Save) -> Option<String> {
    let profile = save.objects.iter().find(|o| type_matches(&o.type_name, "Profile_TA"))?;
    profile.props.iter().find_map(|p| match (&p.name[..], &p.value) {
        ("ProfileName", Value::Str(Some(s))) => Some(s.clone()),
        _ => None,
    })
}

pub fn has_object_refs(props: &[Prop]) -> bool {
    props.iter().any(|p| match &p.value {
        Value::Object(_) => true,
        Value::Struct { body: StructBody::Props(v), .. } => has_object_refs(v),
        Value::Struct { body: StructBody::Raw(_), .. } => true,
        Value::Array(Array::Raw { .. }) => true,
        Value::Array(Array::Struct(items)) => items.iter().any(|i| has_object_refs(i)),
        Value::Array(Array::StructClass(items)) => items.iter().any(|(_, i)| has_object_refs(i)),
        _ => false,
    })
}

/// One settings object as stored in a preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetObject {
    pub suffix: String,
    pub type_name: String,
    pub props: Vec<Prop>,
}

/// Reads the objects of a tab from a save. Errors when one is missing or ambiguous.
pub fn read_tab(save: &Save, tab: Tab) -> Result<Vec<PresetObject>> {
    let mut out = Vec::new();
    for s in tab.objects() {
        let hits = locate(save, s);
        if hits.len() != 1 {
            return Err(Error::other(format!("expected exactly one {} in the save, found {}", s.suffix, hits.len())));
        }
        let o = &save.objects[hits[0]];
        out.push(PresetObject { suffix: s.suffix.to_string(), type_name: o.type_name.clone(), props: o.props.clone() });
    }
    Ok(out)
}

/// Replaces the tab's objects wholesale; the destination keeps its object indices.
/// Nothing is modified when any object is missing or unsafe to copy.
pub fn write_tab(save: &mut Save, tab: Tab, objects: &[PresetObject]) -> Result<()> {
    let mut targets = Vec::new();
    for s in tab.objects() {
        let Some(po) = objects.iter().find(|o| o.suffix == s.suffix) else {
            return Err(Error::other(format!("preset has no {}", s.suffix)));
        };
        if has_object_refs(&po.props) {
            return Err(Error::other(format!("{} holds object references and cannot be copied between saves", s.suffix)));
        }
        let hits = locate(save, s);
        if hits.len() != 1 {
            return Err(Error::other(format!("{} not found in this save", s.suffix)));
        }
        if save.objects[hits[0]].type_name != po.type_name {
            return Err(Error::other(format!("{} has a different class in this save", s.suffix)));
        }
        targets.push((hits[0], po));
    }
    for (i, po) in targets {
        save.objects[i].props = po.props.clone();
    }
    Ok(())
}
