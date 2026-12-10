# RL Presets - spec

Very lightweight Windows GUI (Rust) to save, view, edit and apply Rocket League settings presets, per settings tab, across multiple Steam and Epic accounts.

Format reference: `spike/FINDINGS.md` + Python reference implementation in `spike/` (bit-exact round-trip verified). In-game verified 2026-12-10: a rewritten Epic save (camera object replaced) loads fine, values show in game, and persist after the game rewrites the save on exit.

## Stack
- Rust stable, toolchain `x86_64-pc-windows-gnu` (no MSVC on this PC).
- `eframe`/`egui` with the `glow` renderer (smaller/lighter than wgpu). Single `.exe`, no installer.
- Release profile: `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`. Hide console window in release (`windows_subsystem = "windows"`).
- Crates kept minimal: `aes` (ECB = raw block ops), `serde`/`serde_json`, `directories` (or `dirs`), `sysinfo`-free process check (use `windows-sys`/`tasklist` alternative of choice, keep binary small).

## Data locations
- RL root: `%USERPROFILE%\Documents\My Games\Rocket League\TAGame\` (resolve Documents via known-folder, not hardcoded).
- Steam saves: `SaveData\DBE_Production\<steamid64>.save`. Epic: `SaveDataEpic\DBE_Production\<32-hex>.save`. Ignore `_1`, `_2`, ... (game-managed backups; the suffix rotates) and `SaveData.save`.
- Global ini: `Config\TASystemSettings.ini`, `Config\TAInput.ini` (shared by all accounts).
- App data: `%APPDATA%\rl-presets\` -> `presets\<slug>.json`, `accounts.json` (aliases/known names), `backups\<account-id>\<timestamp>.save` (+ ini backups), keep last 20 per account.

## Accounts
- List all Steam + Epic saves, with platform badge and last-modified time.
- Names: Steam -> `ProfileName` of the primary `Profile_TA` in the save. Epic -> parse `Logs\Launch*.log` (incl. `Launch-backup-*.log`): `-epicusername=<name>` on the command line + `SaveFileName=(...\<id>.save)` in the same log. Cache found names in `accounts.json`. Unknown -> show short id; user can set an alias (alias wins).
- A save may hold more than one `Profile_TA` (splitscreen "Player 2"); only the primary (first) profile is read/written.

## Tabs (toggleable units)
| Tab | Source | Scope |
|---|---|---|
| Camera | `ProfileCameraSave_TA` | per account |
| Audio | `SoundSettingsSave_TA` | per account |
| Gameplay | `GameplaySettingsSave_TA` + `ProfileGameplaySave_TA` | per account |
| Controls | `ProfileControlsSave_TA` + `ProfileGamepadSave_TA` + `ProfilePCSave_TA` | per account |
| Quick chat | `ProfileQuickChatSave_TA` | per account |
| Video | `VideoSettingsSavePC_TA` (save) + `TASystemSettings.ini` `[SystemSettings]` section | save part per account, ini part global |
| Mouse & keybinds (ini) | `TAInput.ini` `[TAGame.PlayerInput_TA]` section | global (all accounts) |
Loadouts: out of scope (object-graph references).
Tabs marked global get a visible "applies to all accounts on this PC" note.

## Presets
- Create = snapshot: pick account + tabs -> name -> stored JSON (per tab: the object(s) as property trees; ini tabs as the section's key/value lines in order).
- View: per tab, readable list of properties (struct fields flattened, e.g. `Camera.FOV`).
- Edit: scalar values (float/int/bool/enum-name/string) editable inline. Properties absent from the snapshot (= game default) are shown as "game default" with an option to set an explicit value; never invent default numbers. Arrays (bindings) view-only in v1.
- Rename, duplicate, delete (delete via in-app confirm modal, not a native popup).

## Apply
- Pick preset, pick one or more accounts (checkboxes), tab toggles (only tabs present in the preset; "All" toggle). 
- If `RocketLeague.exe` runs: in-app modal "Rocket League is open. Close it?" -> graceful close (WM_CLOSE), wait up to ~15 s; still running -> second modal offering force-kill. Never apply while running.
- Per account: backup -> load save -> replace each selected tab's object(s) wholesale (dst keeps its object index; refuse if a copied object contains an ObjectProperty) -> serialize -> encrypt + CRC -> write main `.save` atomically (temp file + rename). Ini tabs: backup file, replace only that section, keep the rest of the file byte-identical.
- Missing object in destination save -> skip that tab for that account and report it.
- Result summary per account/tab. "Restore last backup" per account.

## UI
- Left: accounts list. Center: presets list + selected preset detail (tabs as collapsible sections). Bottom/action bar: apply panel.
- English UI text. No em dashes anywhere in UI strings.
- Dark theme default (egui).

## Non-goals v1
Loadouts, editing bindings arrays, auto-detect running account, cloud-sync handling (verified not reverting on Epic; Steam untested).
