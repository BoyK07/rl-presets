# RL Presets - UX redesign brief

Problem with v1: flat list of identical cards with unexplained checkboxes and three buttons each, empty center, no guidance on how the app works. Goal: looks polished, explains itself, the main flow (create preset -> apply to accounts with chosen tabs) is obvious without reading docs.

## Mental model shown in the UI
"A preset is a saved copy of your Rocket League settings. Save one from any account, tweak it if you want, then apply it to one or more accounts, choosing which settings tabs to copy."
This sentence (or close) appears in the empty state and as a small "How it works" help popover (? icon in the header).

## Layout
- Window default 1120x740, min 900x600. Title "RL Presets".
- **Header bar** (full width): app name + small logo glyph left; right side: Rocket League status pill ("Rocket League closed" green dot / "Rocket League running" amber dot, re-checked every ~2 s), refresh icon button, help (?) icon button.
- **Left nav rail** (~200 px): icon + label items: Presets (default), Accounts, Backups. Active item highlighted with accent bar + tinted background.
- Content area with generous padding (24 px).

## Presets page
Two panes: preset list (~300 px) + detail.
- List top: primary button "+ New preset" (full width). Below: preset cards: name (semibold), "from <account>" + platform badge, date, row of small tab icons for included tabs. Selected card: accent border.
- **Empty state** (no presets): centered icon, title "No presets yet", the mental-model sentence, a 3-step numbered "How it works" (1 Save settings from an account. 2 Tweak values if you like. 3 Apply to accounts, choosing which tabs.), primary button "Create your first preset".
- **Detail**: header with preset name (pencil icon -> inline rename), subline "Saved from <account> on <date>". Right: primary accent button "Apply to accounts...", icon buttons Duplicate, Delete (confirm modal).
- Below header: horizontal tab bar like the in-game settings: Camera, Audio, Gameplay, Controls, Quick chat, Video, Mouse & keybinds. Tabs not in the preset are dimmed with tooltip "Not in this preset".
- Tab content = friendly settings form, like the game: label left (in-game wording), control right.
  - Known numeric settings get sliders with in-game ranges + value text, e.g. Camera: Field of view 60-110, Distance 100-400, Height 40-200, Angle -15..0, Stiffness 0-1, Swivel speed 1-10, Transition speed 1-2. Audio volumes 0-1 shown as 0-100%. Unknown floats: drag value.
  - Bools -> toggle switches. Enums -> dropdown with readable names (strip prefixes like `CameraSettingsPreset_`, split CamelCase).
  - Property absent from the preset (= game default): control greyed, pill "Game default", small "Set value" link that makes it explicit. Never invent default numbers.
  - Group related settings under small section headings where it helps (e.g. Controls: Sensitivity, Deadzones, Vibration; Video: Display, Quality).
  - Collapsible "Advanced: all stored values" at the bottom with the raw property tree (what v1 showed), read-only for arrays.
  - Global tabs (Video ini part, Mouse & keybinds) show an info banner: "These settings live in a file shared by all accounts on this PC."
- Unsaved edits -> sticky bottom bar: "Unsaved changes" + [Discard] [Save]. Switching preset with unsaved changes -> confirm modal.

## New preset (modal wizard, 2 steps, step indicator)
1. "Copy settings from" - account cards (platform badge, name, last played) to pick one.
2. "Name and tabs" - name field prefilled "<account name> <dd-mm-yyyy>", tab chips (icon + label, all on), "All / None" quick links, note under global tabs. Buttons Back / Create preset.
After create: select it and show a toast "Preset created".

## Apply (modal wizard, 3 steps, step indicator)
1. "Apply to which accounts?" - account cards with checkbox, "Select all". The preset's source account marked "(source)".
2. "Which settings?" - tab chips limited to tabs in the preset, all on by default, "All / None". Global tab chips carry a small globe icon + note.
3. "Review" - plain sentence summary: "Copy Camera and Audio to 2 accounts: frietjemet, themodofdiscord. A backup of each account is made first." If Rocket League is running: amber banner "Rocket League is running. It has to be closed first." + button "Close Rocket League" (graceful close; if still running after timeout, offer Force close in the banner). Apply button disabled while running.
Result view in the same modal: per account a row with green check / red cross and per-tab notes (e.g. "Quick chat skipped: not present in this save"). Button Done.

## Accounts page
List of account rows/cards: platform badge, display name (pencil -> rename alias), short id in monospace muted, "Last played <ago>". Actions per row as clear labeled buttons: "Save as preset" and "Backups". Unknown name hint (muted): "Name unknown. Start the game on this account once, or give it a name."

## Backups page
Grouped per account (collapsible), newest first: timestamp, size, [Restore] (confirm modal that says a backup of the current state is made first, and actually do that). Section "Shared settings files" for TASystemSettings.ini / TAInput.ini backups.

## Feedback
Toasts bottom-right (success green, error red, auto-dismiss ~4 s, errors stay until closed). No native popups.

## Visual style
- Dark: bg #0F1420, panels/rail #141B28, cards #1B2434, card hover #212C40, borders #2A3550, text #E6EAF2, muted #8A94A8, accent #3B82F6 (hover #5B9BFF), success #22C55E, warning #F59E0B, danger #EF4444.
- Badges: Steam bg #1B2838 text #66C0F4; Epic bg #2B2B2B text #F2F2F2. Small, rounded, uppercase 11 px.
- Corner radius: cards 10, buttons/inputs 8, chips 999 (pill). Spacing scale 4/8/12/16/24. Buttons min height 32, primary filled accent, secondary subtle filled, danger red outline.
- Typography: embed Inter (Regular + SemiBold). Sizes: page title 22, section 16, body 14, small 12.
- Icons: `egui-phosphor` (regular). Tab icons e.g. camera, speaker-high, game-controller, joystick, chat-circle, monitor, mouse.
- No em dashes in any UI string.
