//! Name sync end to end on a temp tree: logs, TcNo, loginusers.vdf, a faked online lookup, aliases.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rl_presets::accounts::{self, AccountsFile, NameSource};
use rl_presets::app::sync_summary;
use rl_presets::env::{Env, Platform};
use rl_presets::net::{FakeFetcher, NoFetcher};

const STEAM: &str = "76561198000000001";
const E1: &str = "0b84bb47131641e091b62e24db44e77d";
const E2: &str = "36f8391b17ae4beb8bc0c53388935ca7";
const E3: &str = "75af7c5fa2224653a41b8acbc4b699d3";
const E4: &str = "eaea62ff68324640bd2da5084c921a2d";

fn temp_env(tag: &str) -> Env {
    let base = std::env::temp_dir().join(format!("rl-presets-names-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let env = Env::new(base.join("TAGame"), base.join("appdata"));
    for p in [Platform::Steam, Platform::Epic] {
        std::fs::create_dir_all(env.save_dir(p)).unwrap();
    }
    std::fs::create_dir_all(env.logs_dir()).unwrap();
    std::fs::create_dir_all(env.tcno_file.parent().unwrap()).unwrap();
    std::fs::create_dir_all(env.steam_dir.join("config")).unwrap();
    // the names never come from the save content in these tests, so dummy bytes do
    std::fs::write(env.save_dir(Platform::Steam).join(format!("{STEAM}.save")), b"x").unwrap();
    for id in [E1, E2, E3, E4] {
        std::fs::write(env.save_dir(Platform::Epic).join(format!("{id}.save")), b"x").unwrap();
    }
    env
}

fn write_log(env: &Env, file: &str, age_secs: u64, lines: &[(&str, &str)]) {
    let path = env.logs_dir().join(file);
    let text: String = lines.iter().map(|(n, id)| format!("Init: Command line: -epicapp=Sugar -epicusername={n} -epicuserid={} -epiclocale=en\n", id.to_uppercase())).collect();
    std::fs::write(&path, text).unwrap();
    set_age(&path, age_secs);
}

fn set_age(path: &Path, age_secs: u64) {
    let f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(age_secs)).unwrap();
}

fn write_vdf(env: &Env, persona: &str) {
    let vdf = format!("\"users\"\n{{\n\t\"{STEAM}\"\n\t{{\n\t\t\"AccountName\"\t\t\"login\"\n\t\t\"PersonaName\"\t\t\"{persona}\"\n\t}}\n}}\n");
    std::fs::write(env.steam_dir.join("config").join("loginusers.vdf"), vdf).unwrap();
}

fn by_raw<'a>(accs: &'a [accounts::Account], raw: &str) -> &'a accounts::Account {
    accs.iter().find(|a| a.raw_id == raw).unwrap()
}

fn online(name: &str) -> FakeFetcher {
    FakeFetcher(BTreeMap::from([(STEAM.to_string(), name.to_string())]))
}

fn cleanup(env: &Env) {
    let _ = std::fs::remove_dir_all(env.app_data.parent().unwrap());
}

#[test]
fn sync_resolves_every_source_with_priority() {
    let env = temp_env("priority");
    // newest log mention wins over an older log; E2 is in TcNo as well but the log wins
    write_log(&env, "Launch.log", 100, &[("NewName", E1), ("LogName", E2)]);
    write_log(&env, "Launch-backup-1.log", 9 * 86_400, &[("OldName", E1)]);
    std::fs::write(env.tcno_file.clone(), format!("{{ \"{E2}\": \"TcnoName2\", \"{E3}\": \"TcnoName3\", \"\": \"x\" }}")).unwrap();
    write_vdf(&env, "LoginName");

    let (accs, report) = accounts::sync_names(&env, &online("ProfileName"));
    let e1 = by_raw(&accs, E1);
    assert_eq!((e1.detected_name.as_deref(), e1.name_source), (Some("NewName"), Some(NameSource::GameLog)));
    assert!(e1.name_seen > 0);
    assert_eq!(by_raw(&accs, E2).detected_name.as_deref(), Some("LogName"));
    let e3 = by_raw(&accs, E3);
    assert_eq!((e3.detected_name.as_deref(), e3.name_source), (Some("TcnoName3"), Some(NameSource::TcNo)));
    let e4 = by_raw(&accs, E4);
    assert_eq!((e4.detected_name.as_deref(), e4.name_source), (None, None));
    let st = by_raw(&accs, STEAM);
    assert_eq!((st.detected_name.as_deref(), st.name_source), (Some("ProfileName"), Some(NameSource::SteamProfile)));
    assert_eq!((report.updated.len(), report.unchanged, report.unknown), (4, 0, 1));
    cleanup(&env);
}

#[test]
fn steam_falls_back_to_login_file_and_stored_profile_survives_offline() {
    let env = temp_env("steam");
    write_vdf(&env, "LoginName");
    // online lookup fails: loginusers.vdf
    let (accs, _) = accounts::sync_names(&env, &NoFetcher);
    assert_eq!((by_raw(&accs, STEAM).detected_name.as_deref(), by_raw(&accs, STEAM).name_source), (Some("LoginName"), Some(NameSource::SteamLogin)));
    // online works: profile wins and is reported as old -> new
    let (accs, report) = accounts::sync_names(&env, &online("ProfileName"));
    assert_eq!(by_raw(&accs, STEAM).name_source, Some(NameSource::SteamProfile));
    assert!(report.updated.iter().any(|c| c.old.as_deref() == Some("LoginName") && c.new == "ProfileName"));
    // later offline rounds (start-up scan, failed lookup) keep the profile name
    assert_eq!(by_raw(&accounts::scan(&env), STEAM).detected_name.as_deref(), Some("ProfileName"));
    let (accs, report) = accounts::sync_names(&env, &NoFetcher);
    assert_eq!(by_raw(&accs, STEAM).detected_name.as_deref(), Some("ProfileName"));
    assert!(report.updated.is_empty());
    // a renamed profile is picked up again
    let (accs, report) = accounts::sync_names(&env, &online("Renamed"));
    assert_eq!(by_raw(&accs, STEAM).detected_name.as_deref(), Some("Renamed"));
    assert_eq!(report.updated.len(), 1);
    cleanup(&env);
}

#[test]
fn log_names_are_kept_when_logs_rotate_away_and_renames_are_picked_up() {
    let env = temp_env("rotate");
    write_log(&env, "Launch.log", 3600, &[("First", E1)]);
    let (accs, _) = accounts::sync_names(&env, &NoFetcher);
    let seen = by_raw(&accs, E1).name_seen;
    std::fs::remove_file(env.logs_dir().join("Launch.log")).unwrap();
    let (accs, report) = accounts::sync_names(&env, &NoFetcher);
    let e1 = by_raw(&accs, E1);
    assert_eq!((e1.detected_name.as_deref(), e1.name_source, e1.name_seen), (Some("First"), Some(NameSource::GameLog), seen));
    assert_eq!(report.unchanged, 1);
    // the player renamed themselves: a newer log mention wins
    write_log(&env, "Launch.log", 10, &[("Second", E1)]);
    let (accs, report) = accounts::sync_names(&env, &NoFetcher);
    assert_eq!(by_raw(&accs, E1).detected_name.as_deref(), Some("Second"));
    assert_eq!(report.updated, vec![accounts::NameChange { old: Some("First".into()), new: "Second".into() }]);
    cleanup(&env);
}

#[test]
fn alias_always_wins_and_is_never_overwritten() {
    let env = temp_env("alias");
    write_log(&env, "Launch.log", 100, &[("LogName", E1)]);
    write_vdf(&env, "LoginName");
    let id = format!("epic-{E1}");
    accounts::set_alias(&env, &id, "My Alias").unwrap();
    accounts::set_alias(&env, &format!("steam-{STEAM}"), "Main").unwrap();
    let (accs, _) = accounts::sync_names(&env, &online("ProfileName"));
    let e1 = by_raw(&accs, E1);
    assert_eq!((e1.display_name().as_str(), e1.detected_name.as_deref()), ("My Alias", Some("LogName")));
    assert_eq!(by_raw(&accs, STEAM).display_name(), "Main");
    let file = AccountsFile::load(&env);
    assert_eq!(file.aliases[&id], "My Alias");
    assert_eq!(file.aliases[&format!("steam-{STEAM}")], "Main");
    assert_eq!(file.names[&id].name, "LogName");
    cleanup(&env);
}

#[test]
fn summary_lists_changes() {
    let env = temp_env("summary");
    write_log(&env, "Launch.log", 100, &[("A", E1)]);
    let (_, report) = accounts::sync_names(&env, &NoFetcher);
    let text = sync_summary(&report);
    assert_eq!(text, "Names synced: 1 updated, 0 unchanged, 4 unknown\nUnknown -> A");
    cleanup(&env);
}
