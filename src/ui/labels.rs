//! In-game wording, ranges and small formatting helpers.

use std::time::SystemTime;

use egui_phosphor::regular as ph;

use crate::accounts::{Account, NameSource};
use crate::save::tabs::Tab;

#[derive(Debug, Clone, Copy)]
pub enum Ctl {
    /// Slider with an in-game range.
    Slider { min: f32, max: f32, step: f32, decimals: usize },
    /// 0..1 shown as 0..100 %.
    Percent,
    Toggle,
    Enum,
    /// Drag value, for numbers without a known range.
    Number,
    Text,
}

#[derive(Debug, Clone, Copy)]
pub struct Info {
    pub obj: &'static str,
    pub path: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub ctl: Ctl,
}

const fn s(min: f32, max: f32, step: f32, decimals: usize) -> Ctl {
    Ctl::Slider { min, max, step, decimals }
}

macro_rules! row {
    ($obj:expr, $path:expr, $label:expr, $group:expr, $ctl:expr) => {
        Info { obj: $obj, path: $path, label: $label, group: $group, ctl: $ctl }
    };
}

const CAM: &str = "ProfileCameraSave_TA";
const SND: &str = "SoundSettingsSave_TA";
const GP: &str = "GameplaySettingsSave_TA";
const PGP: &str = "ProfileGameplaySave_TA";
const CTL: &str = "ProfileControlsSave_TA";
const PAD: &str = "ProfileGamepadSave_TA";
const PC: &str = "ProfilePCSave_TA";
const VID: &str = "VideoSettingsSavePC_TA";

/// Every setting that gets a friendly row. Order is the display order within a group.
pub static SETTINGS: &[Info] = &[
    row!(CAM, "Camera.FOV", "Field of view", "Camera", s(60.0, 110.0, 1.0, 0)),
    row!(CAM, "Camera.Distance", "Distance", "Camera", s(100.0, 400.0, 1.0, 0)),
    row!(CAM, "Camera.Height", "Height", "Camera", s(40.0, 200.0, 1.0, 0)),
    row!(CAM, "Camera.Pitch", "Angle", "Camera", s(-15.0, 0.0, 1.0, 0)),
    row!(CAM, "Camera.Stiffness", "Stiffness", "Camera", s(0.0, 1.0, 0.01, 2)),
    row!(CAM, "Camera.SwivelSpeed", "Swivel speed", "Camera", s(1.0, 10.0, 0.1, 1)),
    row!(CAM, "Camera.TransitionSpeed", "Transition speed", "Camera", s(1.0, 2.0, 0.1, 1)),
    row!(CAM, "Camera.FreeLookSpeed", "Free look speed", "Free look", Ctl::Number),
    row!(CAM, "CameraKBM.FreeLookSpeed", "Free look, mouse & keys", "Free look", Ctl::Number),
    row!(CAM, "CameraController.FreeLookSpeed", "Free look, controller", "Free look", Ctl::Number),
    row!(CAM, "CameraSettingsPreset", "Camera preset", "Behavior", Ctl::Enum),
    row!(CAM, "bEnableCameraShake", "Camera shake", "Behavior", Ctl::Toggle),
    row!(CAM, "bUseBallCamIndicator", "Ball cam indicator", "Behavior", Ctl::Toggle),
    row!(CAM, "bReplayScorerView", "Scorer view in goal replays", "Behavior", Ctl::Toggle),
    row!(CAM, "bPrefersSecondaryCamera", "Prefer secondary camera", "Behavior", Ctl::Toggle),
    row!(CAM, "bInvertSwivelPitch", "Invert swivel pitch", "Behavior", Ctl::Toggle),
    row!(CAM, "CameraKBM.bInvertSwivelPitch", "Invert pitch, mouse & keys", "Behavior", Ctl::Toggle),
    row!(CAM, "CameraController.bInvertSwivelPitch", "Invert pitch, controller", "Behavior", Ctl::Toggle),
    row!(CAM, "PrespawnLerpSpeed", "Prespawn lerp speed", "Spawn and demolition", Ctl::Number),
    row!(CAM, "DemoSelectChangeSpawnTime", "Demo select spawn time", "Spawn and demolition", Ctl::Number),
    row!(CAM, "DemoSelectLerpTime", "Demo select lerp time", "Spawn and demolition", Ctl::Number),
    row!(SND, "MasterVolume", "Master volume", "Volume", Ctl::Percent),
    row!(SND, "SoundVolume", "Sound effects", "Volume", Ctl::Percent),
    row!(SND, "MusicVolume", "Music", "Volume", Ctl::Percent),
    row!(SND, "GameplayMusicVolume", "Gameplay music", "Volume", Ctl::Percent),
    row!(SND, "AmbientVolume", "Ambient", "Volume", Ctl::Percent),
    row!(SND, "CrowdVolume", "Crowd", "Volume", Ctl::Percent),
    row!(SND, "VoiceVolume", "Voice", "Volume", Ctl::Percent),
    row!(SND, "OutputType", "Audio output", "Options", Ctl::Enum),
    row!(SND, "MusicStingersSetting", "Music stingers", "Options", Ctl::Enum),
    row!(SND, "bMuteOnFocusLost", "Mute when the window loses focus", "Options", Ctl::Toggle),
    row!(SND, "bOverrideBoostSoundToDefault", "Use the default boost sound", "Options", Ctl::Toggle),
    row!(GP, "UIScale", "UI scale", "Interface", Ctl::Number),
    row!(GP, "NameplateScale", "Nameplate scale", "Interface", Ctl::Number),
    row!(PGP, "HUDMessageThreshold", "HUD messages", "Interface", Ctl::Enum),
    row!(GP, "StatEventDisplayLevel", "Stat events", "Interface", Ctl::Enum),
    row!(GP, "EffectIntensity", "Effects intensity", "Interface", Ctl::Enum),
    row!(PGP, "bMetric", "Use metric units", "Interface", Ctl::Toggle),
    row!(GP, "MatchChatFilter", "Match chat filter", "Chat", Ctl::Enum),
    row!(GP, "QuickChatFilter", "Quick chat filter", "Chat", Ctl::Enum),
    row!(GP, "bForceDefaultColors", "Force default colors", "Colors and visuals", Ctl::Toggle),
    row!(GP, "bFreeplayDefaultTeamColors", "Default team colors in freeplay", "Colors and visuals", Ctl::Toggle),
    row!(GP, "bShowSpecialEventVisuals", "Special event visuals", "Colors and visuals", Ctl::Toggle),
    row!(GP, "bQuickDropOpening", "Quick item drop opening", "Other", Ctl::Toggle),
    row!(GP, "bDisableFreeplayGoals", "Disable goals in freeplay", "Other", Ctl::Toggle),
    row!(GP, "bIsTradingEnabled", "Trading enabled", "Other", Ctl::Toggle),
    row!(PGP, "bAllowTargetedNews_Functional", "Targeted news", "Other", Ctl::Toggle),
    row!(PAD, "SteeringSensitivity", "Steering sensitivity", "Sensitivity", s(0.0, 10.0, 0.01, 2)),
    row!(PAD, "AirControlSensitivity", "Air control sensitivity", "Sensitivity", s(0.0, 10.0, 0.01, 2)),
    row!(PC, "MouseSensitivity", "Mouse sensitivity", "Sensitivity", Ctl::Number),
    row!(PAD, "ControllerDeadzone", "Controller deadzone", "Deadzones", s(0.0, 1.0, 0.01, 2)),
    row!(PAD, "DodgeInputThreshold", "Dodge deadzone", "Deadzones", s(0.0, 1.0, 0.01, 2)),
    row!(CTL, "ForceFeedbackType", "Vibration type", "Vibration", Ctl::Enum),
    row!(CTL, "ForceFeedbackMode", "Vibration mode", "Vibration", Ctl::Enum),
    row!(CTL, "ForceFeedbackScale", "Vibration strength", "Vibration", Ctl::Number),
    row!(CTL, "bPushToTalk", "Push to talk", "Other", Ctl::Toggle),
    row!(PC, "bAirPitchSafetyEnabled", "Air pitch safety", "Other", Ctl::Toggle),
    row!(CTL, "ControlPresetName", "Controls preset name", "Other", Ctl::Text),
    row!(VID, "Resolution", "Resolution", "Display", Ctl::Text),
    row!(VID, "WindowMode", "Window mode (number)", "Display", Ctl::Number),
    row!(VID, "MaxFPS", "Max FPS", "Display", Ctl::Number),
    row!(VID, "bVsync", "VSync", "Display", Ctl::Toggle),
    row!(VID, "bShowWeatherFX", "Weather effects", "Quality", Ctl::Toggle),
    row!(VID, "bShowLightShafts", "Light shafts", "Quality", Ctl::Toggle),
    row!(VID, "bShowLensFlares", "Lens flares", "Quality", Ctl::Toggle),
];

/// Enum members seen in real saves. The editor never offers a value the game was not seen to write.
pub fn enum_options(enum_name: &str) -> &'static [&'static str] {
    match enum_name {
        "ECameraSettingsPreset" => &["CameraSettingsPreset_Custom"],
        "EMusicStingersSetting" => &["MusicStingers_Off", "MusicStingers_AlwaysOn"],
        "EChatFilter" => &["ChatFilter_None", "ChatFilter_TeamPreset"],
        "EEffectsIntensity" => &["EI_Low"],
        "EAkOutputType" => &["AKOT_Headphones"],
        "EStatEventDisplayLevels" => &["SEDL_All"],
        "EHUDMessageLevel" => &["HUDMessageLevel_GameUpdates", "HUDMessageLevel_Essential"],
        "EForceFeedbackType" => &["ForceFeedbackType_Disabled"],
        "EForceFeedbackMode" => &["ForceFeedbackMode_Disabled", "ForceFeedbackMode_All"],
        _ => &[],
    }
}

/// `CameraSettingsPreset_Custom` -> `Custom`, `ChatFilter_TeamPreset` -> `Team preset`.
pub fn enum_label(raw: &str) -> String {
    let word = raw.split_once('_').map(|(_, rest)| rest).unwrap_or(raw);
    let mut out = String::new();
    let mut prev_lower = false;
    for c in word.chars() {
        if c == '_' {
            out.push(' ');
            prev_lower = false;
        } else if c.is_uppercase() && prev_lower {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
            prev_lower = false;
        } else {
            out.push(c);
            prev_lower = c.is_lowercase();
        }
    }
    out
}

pub fn tab_label(t: Tab) -> &'static str {
    match t {
        Tab::Input => "Mouse & keybinds",
        other => other.label(),
    }
}

pub fn tab_icon(t: Tab) -> &'static str {
    match t {
        Tab::Camera => ph::CAMERA,
        Tab::Audio => ph::SPEAKER_HIGH,
        Tab::Gameplay => ph::GAME_CONTROLLER,
        Tab::Controls => ph::JOYSTICK,
        Tab::Chat => ph::CHAT_CIRCLE,
        Tab::Video => ph::MONITOR,
        Tab::Input => ph::MOUSE,
    }
}

/// Account name without the cut-off id fallback of `display_name`.
pub fn named(a: &Account) -> Option<String> {
    a.alias.clone().filter(|x| !x.trim().is_empty()).or_else(|| a.detected_name.clone())
}

/// Small "where does this name come from" line; `None` while the name is unknown.
pub fn name_source(a: &Account) -> Option<String> {
    if a.alias.as_ref().is_some_and(|x| !x.trim().is_empty()) {
        return Some("alias".into());
    }
    Some(match a.name_source? {
        NameSource::GameLog if a.name_seen > 0 => format!("from game log {}", crate::env::format_date(a.name_seen)),
        NameSource::GameLog => "from game log".into(),
        NameSource::TcNo => "from TcNo".into(),
        NameSource::SteamProfile => "from Steam profile".into(),
        NameSource::SteamLogin => "from Steam login".into(),
        NameSource::SaveFile => "from save file".into(),
    })
}

pub fn account_name(a: &Account) -> String {
    named(a).unwrap_or_else(|| format!("Unknown player ({})", short_id(a)))
}

pub fn short_id(a: &Account) -> String {
    a.raw_id.chars().take(8).collect()
}

pub fn ago(t: SystemTime) -> String {
    let secs = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    let plural = |n: u64, unit: &str| if n == 1 { format!("1 {unit} ago") } else { format!("{n} {unit}s ago") };
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => plural(secs / 60, "minute"),
        3600..=86_399 => plural(secs / 3600, "hour"),
        86_400..=2_591_999 => plural(secs / 86_400, "day"),
        _ => plural(secs / 2_592_000, "month"),
    }
}

pub fn human_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// `Camera and Audio`, `Camera, Audio and Video`.
pub fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {}", rest.join(", "), last),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_labels_are_readable() {
        assert_eq!(enum_label("CameraSettingsPreset_Custom"), "Custom");
        assert_eq!(enum_label("ChatFilter_TeamPreset"), "Team preset");
        assert_eq!(enum_label("HUDMessageLevel_GameUpdates"), "Game updates");
        assert_eq!(enum_label("MusicStingers_AlwaysOn"), "Always on");
        assert_eq!(enum_label("AKOT_Headphones"), "Headphones");
        assert_eq!(enum_label("EI_Low"), "Low");
    }

    #[test]
    fn joins_lists() {
        assert_eq!(join_and(&["A".into(), "B".into(), "C".into()]), "A, B and C");
        assert_eq!(join_and(&["A".into(), "B".into()]), "A and B");
    }

    #[test]
    fn every_table_row_exists_in_the_schema() {
        for i in SETTINGS {
            assert!(crate::schema::entries().iter().any(|e| e.obj == i.obj && e.label() == i.path), "{} {}", i.obj, i.path);
        }
    }
}
