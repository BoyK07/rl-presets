# RL Presets

Small Windows tool to save, edit and apply Rocket League settings per tab (camera, audio, gameplay, controls, quick chat, video, mouse and keybinds) across Steam and Epic accounts.

## Use

1. Start `rl-presets.exe` (single file, no installer).
2. Pick an account on the left and press **Snapshot**: name the preset and choose which settings to include.
3. Select a preset to view or edit values. Settings the game stores only when changed are listed under "Game default, not stored"; type a value and press **Set value** to store one. Press **Save changes**.
4. To apply: check one or more accounts, choose the tabs, press **Apply**. If Rocket League is running the app asks to close it (and offers a force close if it does not exit).
5. Each apply makes a backup first. **Restore backup** per account and the ini restore buttons bring the newest one back. The last 20 backups are kept.

Video and "Mouse & keybinds" also touch `TASystemSettings.ini` / `TAInput.ini`, which are shared by all accounts on this PC. Loadouts and editing of key binding lists are not supported.

Data lives in `%APPDATA%\rl-presets` (`presets\`, `accounts.json`, `backups\`). Epic account names are read from the game's launch logs; give accounts an alias if no name is found.

## Build

See `docker/README.md`.
