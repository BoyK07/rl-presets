use std::path::{Path, PathBuf};

use rl_presets::accounts::{self, Account};
use rl_presets::apply::{apply_preset, restore_account, Outcome};
use rl_presets::env::{Env, Platform};
use rl_presets::presets;
use rl_presets::save::tabs::Tab;
use rl_presets::save::Save;

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("spike").join("samples")
}

fn all_saves() -> Vec<PathBuf> {
    let mut v = Vec::new();
    for dir in [samples(), samples().join("epic_all")] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            v.extend(rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "save")));
        }
    }
    v
}

fn temp_env(tag: &str) -> Env {
    let base = std::env::temp_dir().join(format!("rl-presets-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let env = Env::new(base.join("TAGame"), base.join("appdata"));
    std::fs::create_dir_all(env.save_dir(Platform::Steam)).unwrap();
    std::fs::create_dir_all(env.save_dir(Platform::Epic)).unwrap();
    std::fs::create_dir_all(env.config_file("x").parent().unwrap()).unwrap();
    env
}

fn account_for(env: &Env, platform: Platform, id: &str, src: &Path) -> Account {
    let path = env.save_dir(platform).join(format!("{id}.save"));
    std::fs::copy(src, &path).unwrap();
    Account {
        id: format!("{}-{id}", platform.label().to_lowercase()),
        platform,
        raw_id: id.into(),
        path,
        modified: std::time::SystemTime::now(),
        detected_name: None,
        name_source: None,
        name_seen: 0,
        alias: None,
    }
}

#[test]
fn round_trip_is_bit_exact_on_all_samples() {
    let saves = all_saves();
    if saves.is_empty() {
        eprintln!("no samples, skipping");
        return;
    }
    for p in saves {
        let raw = std::fs::read(&p).unwrap();
        let save = Save::from_file_bytes(&raw).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        assert!(save.to_file_bytes() == raw, "not bit-exact: {}", p.display());
    }
}

#[test]
fn apply_matches_python_reference() {
    let steam = samples().join("steam.save");
    let dst = samples().join("epic_0b84bb47131641e091b62e24db44e77d.save");
    let expected = samples().join("expected_apply_camera.save");
    if !steam.exists() || !dst.exists() || !expected.exists() {
        eprintln!("samples missing, skipping");
        return;
    }
    let env = temp_env("apply");
    let src_acc = account_for(&env, Platform::Steam, "76561198000000001", &steam);
    let dst_acc = account_for(&env, Platform::Epic, "0b84bb47131641e091b62e24db44e77d", &dst);
    let tabs = [Tab::Camera, Tab::Chat, Tab::Controls];
    let (data, warnings) = presets::snapshot(&env, &src_acc.path, &tabs).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let preset = presets::create(&env, "Boy test", data).unwrap();
    let reloaded = presets::list(&env);
    assert_eq!(reloaded, vec![preset.clone()]);

    let results = apply_preset(&env, &preset, std::slice::from_ref(&dst_acc), &tabs);
    assert!(results[0].error.is_none(), "{:?}", results[0].error);
    for t in &results[0].tabs {
        assert_eq!(t.outcome, Outcome::Applied, "{:?}", t.tab);
    }
    assert_eq!(std::fs::read(&dst_acc.path).unwrap(), std::fs::read(&expected).unwrap());

    restore_account(&env, &dst_acc).unwrap();
    assert_eq!(std::fs::read(&dst_acc.path).unwrap(), std::fs::read(&dst).unwrap());
    let _ = std::fs::remove_dir_all(env.app_data.parent().unwrap());
}

#[test]
fn scan_lists_accounts_and_ignores_backup_suffixes() {
    let steam = samples().join("steam.save");
    let epic = samples().join("epic_0b84bb47131641e091b62e24db44e77d.save");
    if !steam.exists() || !epic.exists() {
        return;
    }
    let env = temp_env("scan");
    account_for(&env, Platform::Steam, "76561198000000001", &steam);
    account_for(&env, Platform::Epic, "0b84bb47131641e091b62e24db44e77d", &epic);
    std::fs::copy(&steam, env.save_dir(Platform::Steam).join("76561198000000001_1.save")).unwrap();
    std::fs::copy(&steam, env.save_dir(Platform::Steam).join("SaveData.save")).unwrap();
    std::fs::create_dir_all(env.logs_dir()).unwrap();
    std::fs::write(
        env.logs_dir().join("Launch.log"),
        "Init: Command line: -epicusername=boy_epic -epicuserid=0b84bb47131641e091b62e24db44e77d\n",
    )
    .unwrap();
    let accs = accounts::scan(&env);
    assert_eq!(accs.len(), 2);
    let steam_acc = accs.iter().find(|a| a.platform == Platform::Steam).unwrap();
    assert_eq!(steam_acc.detected_name.as_deref(), Some("frietjemet"));
    let epic_acc = accs.iter().find(|a| a.platform == Platform::Epic).unwrap();
    assert_eq!(epic_acc.display_name(), "boy_epic");
    accounts::set_alias(&env, &epic_acc.id, "Alt").unwrap();
    let accs = accounts::scan(&env);
    assert_eq!(accs.iter().find(|a| a.platform == Platform::Epic).unwrap().display_name(), "Alt");
    let _ = std::fs::remove_dir_all(env.app_data.parent().unwrap());
}

#[test]
fn ini_tab_replaces_only_its_section() {
    let steam = samples().join("steam.save");
    if !steam.exists() {
        return;
    }
    let env = temp_env("ini");
    let acc = account_for(&env, Platform::Steam, "76561198000000001", &steam);
    let input = "[Engine.PlayerInput]\r\nA=1\r\n\r\n[TAGame.PlayerInput_TA]\r\nMouseSensitivity=60.0\r\nBind=(X)\r\n\r\n[Other]\r\nz=1\r\n";
    std::fs::write(env.config_file("TAInput.ini"), input).unwrap();
    let (data, w) = presets::snapshot(&env, &acc.path, &[Tab::Input]).unwrap();
    assert!(w.is_empty());
    let mut preset = presets::create(&env, "ini", data).unwrap();
    preset.tabs.get_mut(&Tab::Input).unwrap().ini.as_mut().unwrap()[0] = "MouseSensitivity=33.0".into();
    let res = apply_preset(&env, &preset, &[], &[Tab::Input]);
    assert_eq!(res[0].tabs[0].outcome, Outcome::Applied);
    let out = std::fs::read_to_string(env.config_file("TAInput.ini")).unwrap();
    assert_eq!(out, input.replace("MouseSensitivity=60.0", "MouseSensitivity=33.0"));
    let _ = std::fs::remove_dir_all(env.app_data.parent().unwrap());
}
