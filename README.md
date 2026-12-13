# RL Presets

Small Windows tool to save, edit and apply Rocket League settings per tab (camera, audio, gameplay, controls, quick chat, video, mouse and keybinds) across Steam and Epic accounts.

## Download

Get `rl-presets.exe` from the newest release: https://github.com/BoyK07/rl-presets/releases/latest/download/rl-presets.exe

It is one portable file: no installer, no admin rights. Put it anywhere and double-click it. The exe is not code-signed, so Windows SmartScreen may say "Windows protected your PC": click **More info** and then **Run anyway**.

Every push to `main` builds a new exe on GitHub Actions (`.github/workflows/build.yml`) and replaces the `latest` release. A tag like `v0.2.0` makes a versioned release.

## Use

1. Start `rl-presets.exe` (single file, no installer).
2. Pick an account on the left and press **Snapshot**: name the preset and choose which settings to include.
3. Select a preset to view or edit values. Settings the game stores only when changed are listed under "Game default, not stored"; type a value and press **Set value** to store one. Press **Save changes**.
4. To apply: check one or more accounts, choose the tabs, press **Apply**. If Rocket League is running the app asks to close it (and offers a force close if it does not exit).
5. Each apply makes a backup first. **Restore backup** per account and the ini restore buttons bring the newest one back. The last 20 backups are kept.

Video and "Mouse & keybinds" also touch `TASystemSettings.ini` / `TAInput.ini`, which are shared by all accounts on this PC. Loadouts and editing of key binding lists are not supported.

Data lives in `%APPDATA%\rl-presets` (`presets\`, `accounts.json`, `backups\`). Account names are detected, never typed in: **Sync names** on the Accounts page (also run once at start) looks every account up again.
- Epic: newest mention in the game's `Launch*.log` (kept in `accounts.json` with the log date, since the game keeps only ~5 logs), then the TcNo Account Switcher `LoginCache\Epic Games\ids.json` if you have it.
- Steam: your public Steam profile (online, 5 s timeout, in the background), then `config\loginusers.vdf` of the Steam folder (path from the registry), then the name stored in the save.
- A name you give an account yourself (pencil icon) always wins and is never overwritten. Each account shows where its name came from.

## Build

Everything that compiles, tests or renders runs in Docker (this is a game PC; nothing may open a window on the host).

```
export MSYS_NO_PATHCONV=1
docker/run.sh cargo test
docker/run.sh cargo clippy --all-targets -- -D warnings
docker/run.sh cargo clippy --target x86_64-pc-windows-gnu -- -D warnings
docker/run.sh cargo build --release --target x86_64-pc-windows-gnu   # exe lands in the rlp-target volume
docker/run.sh bash docker/shots.sh                                   # screenshots into docs/screenshots/ (not tracked)
```

`run.sh` builds the image on first use and limits it to 3 CPUs / 5 GB. Cargo registry and `CARGO_TARGET_DIR=/target` live in named volumes (`rlp-cargo-registry`, `rlp-target`), never in the host `target/`.
Screenshots use the `screenshot` feature (`RLP_SCREENSHOT=<png>`) under `xvfb-run`, with `RLP_RL_ROOT` / `RLP_DATA_DIR` pointing at a fixture built by `examples/fixture.rs`.
