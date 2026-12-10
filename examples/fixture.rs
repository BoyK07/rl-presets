//! Dev tool: builds a throwaway Rocket League tree plus app data from `spike/samples/` for screenshots.
//!
//! `cargo run --example fixture -- <out-dir>` then start the app with
//! `RLP_RL_ROOT=<out-dir>/rl/TAGame RLP_DATA_DIR=<out-dir>/data`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rl_presets::accounts;
use rl_presets::env::{Env, Platform};
use rl_presets::presets::{self, Source};
use rl_presets::save::tabs::{Tab, ALL_TABS};

const STEAM_ID: &str = "76561198012345678";
const EPIC: [&str; 4] = ["0b84bb47131641e091b62e24db44e77d", "36f8391b17ae4beb8bc0c53388935ca7", "75af7c5fa2224653a41b8acbc4b699d3", "eaea62ff68324640bd2da5084c921a2d"];

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("usage: fixture <out-dir>"));
    assert!(out.starts_with(std::env::temp_dir()) || out.starts_with("/tmp") || !out.exists(), "refusing to wipe {}: fixture output must be under the temp dir", out.display());
    let _ = fs::remove_dir_all(&out);
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("spike").join("samples");
    let env = Env::new(out.join("rl").join("TAGame"), out.join("data"));
    for p in [Platform::Steam, Platform::Epic] {
        fs::create_dir_all(env.save_dir(p)).unwrap();
    }
    fs::create_dir_all(env.logs_dir()).unwrap();
    fs::create_dir_all(env.config_file("x").parent().unwrap()).unwrap();
    fs::create_dir_all(&env.app_data).unwrap();

    let ago = |secs: u64| SystemTime::now() - Duration::from_secs(secs);
    let steam_path = env.save_dir(Platform::Steam).join(format!("{STEAM_ID}.save"));
    fs::copy(samples.join("steam.save"), &steam_path).unwrap();
    set_mtime(&steam_path, ago(2 * 3600));
    for (i, id) in EPIC.iter().enumerate() {
        let p = env.save_dir(Platform::Epic).join(format!("{id}.save"));
        fs::copy(samples.join("epic_all").join(format!("{id}.save")), &p).unwrap();
        set_mtime(&p, ago([26 * 3600, 3 * 86_400, 12 * 86_400, 40 * 86_400][i]));
    }

    fs::write(
        env.logs_dir().join("Launch.log"),
        format!(
            "Init: Command line: -epicapp=Sugar -epicusername=BoyEpic -epicuserid={} -epiclocale=en\nInit: Command line: -epicapp=Sugar -epicusername=BoySmurf -epicuserid={} -epiclocale=en\n",
            EPIC[0].to_uppercase(),
            EPIC[1].to_uppercase()
        ),
    )
    .unwrap();

    fs::write(
        env.config_file("TASystemSettings.ini"),
        "[Engine.Engine]\nbSmoothFrameRate=False\n\n[SystemSettings]\nResolutionX=2560\nResolutionY=1440\nFullscreen=True\nVsync=False\nMaxFPS=240\nTextureDetail=TQ_High\nShadowQuality=Q_Low\nAntiAliasing=AA_FXAA\n\n[Other]\nKeep=1\n",
    )
    .unwrap();
    fs::write(
        env.config_file("TAInput.ini"),
        "[TAGame.PlayerInput_TA]\nMouseSensitivity=1.000000\nMouseAccel=0.000000\nBindings=(Name=\"W\",Command=\"Throttle\")\nBindings=(Name=\"S\",Command=\"Reverse\")\nBindings=(Name=\"A\",Command=\"Left\")\nBindings=(Name=\"D\",Command=\"Right\")\n\n[Other]\nKeep=1\n",
    )
    .unwrap();

    // name sources: an old log with a previous name of the first account, TcNo for the third, a Steam login
    // entry (the fake online lookup of the screenshot run overrides it), nothing at all for the fourth
    let old_log = env.logs_dir().join("Launch_backup_2.log");
    fs::write(&old_log, format!("Init: Command line: -epicapp=Sugar -epicusername=BoyEpicOld -epicuserid={} -epiclocale=en\n", EPIC[0].to_uppercase())).unwrap();
    set_mtime(&old_log, ago(5 * 86_400));
    let ext = out.join("ext");
    fs::create_dir_all(ext.join("steam").join("config")).unwrap();
    fs::write(ext.join("tcno-ids.json"), format!("{{ \"{}\": \"BoyTcno\", \"\": \"ignored\" }}", EPIC[2])).unwrap();
    fs::write(
        ext.join("steam").join("config").join("loginusers.vdf"),
        format!("\"users\"\n{{\n\t\"{STEAM_ID}\"\n\t{{\n\t\t\"AccountName\"\t\t\"boy_login\"\n\t\t\"PersonaName\"\t\t\"BoyLogin\"\n\t}}\n}}\n"),
    )
    .unwrap();

    let accts = accounts::scan(&env);
    let by_id = |id: &str| accts.iter().find(|a| a.raw_id == id).expect("account").clone();
    let mk = |name: &str, account: &str, tabs: &[Tab], age: u64| {
        let acc = by_id(account);
        let (data, warnings) = presets::snapshot(&env, &acc.path, tabs).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let source = Source { id: acc.id.clone(), name: acc.display_name(), platform: acc.platform };
        let mut p = presets::create_from(&env, name, data, Some(source)).unwrap();
        p.created = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() - age;
        presets::store(&env, &p).unwrap();
    };
    mk("Comp setup", STEAM_ID, &ALL_TABS, 2 * 86_400);
    mk("Freeplay chill", EPIC[0], &[Tab::Camera, Tab::Audio, Tab::Gameplay], 9 * 86_400);
    mk("Clean video", EPIC[1], &[Tab::Video, Tab::Input], 20 * 86_400);

    let backup = |key: &str, src: &Path, ext: &str, stamps: &[&str]| {
        let dir = env.backups_dir().join(key);
        fs::create_dir_all(&dir).unwrap();
        for s in stamps {
            fs::copy(src, dir.join(format!("{s}-000.{ext}"))).unwrap();
        }
    };
    backup(&format!("steam-{STEAM_ID}"), &steam_path, "save", &["20261205-181530", "20261207-203412", "20261208-193012", "20261209-224501", "20261210-190210"]);
    backup(&format!("epic-{}", EPIC[0]), &env.save_dir(Platform::Epic).join(format!("{}.save", EPIC[0])), "save", &["20261206-120004", "20261209-171233"]);
    backup("TASystemSettings.ini", &env.config_file("TASystemSettings.ini"), "ini", &["20261207-203412", "20261209-224501"]);
    // a stale Steam profile name, so the sync in the screenshot run has a visible old -> new change
    let mut file = accounts::AccountsFile::load(&env);
    file.names.insert(format!("steam-{STEAM_ID}"), accounts::KnownName { name: "OldSteamName".into(), mtime: 0, source: Some(accounts::NameSource::SteamProfile), seen: 0 });
    file.store(&env).unwrap();
    println!("fixture ready in {}", out.display());
    let _ = ALL_TABS;
}

fn set_mtime(path: &Path, t: SystemTime) {
    let f = fs::OpenOptions::new().write(true).open(path).unwrap();
    f.set_modified(t).unwrap();
}
