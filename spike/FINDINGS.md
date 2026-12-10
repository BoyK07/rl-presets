# RL save format - findings (spike, 2026-12-09)

Python reference: `rlcrypto.py` (envelope), `rlsave.py` (codec), `dump.py`, `apply.py`, `verify_apply.py`.
Result: decrypt -> parse -> serialize -> encrypt is **bit-exact** on Steam (2.8 MB, 8181 objects) and both Epic samples. Schema-less: no property had to be stored raw, no size overrides needed.
Plaintext layout checked against RocketRP `SaveData.cs` / `Object.cs` (typed C#, so array element types had to be inferred here).

## 1. Envelope
`u32 LE len | u32 LE crc | len bytes ciphertext` (file length == 8+len).
- AES-256-ECB, key `D78C324A9442943C6D65CE9881854C416899220CC7A14640939B963C932A6FAF`, no padding handling (ciphertext length is a multiple of 16).
- CRC over the **ciphertext**: CRC32 MSB-first, poly 0x04C11DB7, `r=~0xEFCBF201`, per byte `r=(r<<8)^T[(r>>24)^b]`, result `~r`.
- Rust: `aes` crate (ECB via `ecb`/raw block encrypt) + hand-rolled CRC (table above).

## 2. Plaintext
```
u32 F005BA11, u32 7FFFFFFF
i32 engine=868, i32 licensee=34 (RocketRP default says 32; files say 34), i32 type=0
u32 savedata_len            ; counts itself: blob = plain[24 : 20+savedata_len]
blob:  FFFFFFFF + root props            ; root object (no type, props until "None")
       then per table entry i, in order, contiguous: FFFFFFFF + props
u32 nTypes
nTypes * { str type_name, u32 filepos, u32 index }
zero padding to a multiple of 16 (original has 2 bytes here; always re-pad with (-len)%16)
```
- `filepos` = (blob offset of that object's FFFFFFFF marker) + 4. Object i starts at `blob[filepos-4]`. Index == table position.
- Objects are referenced by table index (ObjectProperty, int arrays like `SaveObjects`, `LoadoutSets`, `OnlineProducts`).
- Root props: bFromPreviousSave, OnlineProducts[int idx], MostRecentProductUpdatedTimestamp, PsyNetEnvironment, Profiles[int idx], SaveObjects[int idx], SaveTick, SaveTimestamp.
- Type names are `Package.Class` (e.g. `TAGame.ProfileCameraSave_TA`). Steam sample: 8181 objects (3136 OnlineProduct_TA etc.).

## 3. Strings
`i32 n`: n==0 -> null (distinct from empty); n>0 -> n bytes cp1252 incl. NUL; n<0 -> -n UTF-16LE code units incl. NUL. Writer uses UTF-16 iff any char > 0xFF (same as RocketRP; verified round-trip, parser rejects non-canonical strings).

## 4. Property list
Repeat: `str name`, (`"None"` ends the list), `str type`, `i32 size`, `i32 index`, value. `index` > 0 only for fixed-array slots (same name repeated).
| type | value bytes | `size` |
|---|---|---|
| BoolProperty | 1 byte | **0** (byte not counted) |
| IntProperty / ObjectProperty | i32 | 4 |
| QWordProperty | u64 | 8 |
| FloatProperty | f32 | 4 |
| StrProperty / NameProperty | str | len of encoded str |
| ByteProperty | `str enum_name`, then (enum=="None": 1 raw byte, else `str value`) | bytes **after** the enum name |
| StructProperty | `str struct_name`, then props until "None" | bytes **after** the struct name (body incl. trailing "None") |
| ArrayProperty | `i32 count` + elements | incl. the count |

Array element type is NOT stored. Inferred by trying (size - 4 == 4*count -> i32; ==count -> bytes; ==8*count -> u64; then struct-with-class-header; then plain struct; then strings), each must consume exactly the payload. Seen in samples: int (object refs / ids), byte, str, struct (plain props list per element, e.g. `PCBindings`, `VideoOptions`, `StatValues`), empty. Class-header form (`str "Pkg.Class", FFFFFFFF, props`) is supported by RocketRP but did not occur. No 4-byte float arrays occurred (int vs float would be ambiguous; use a name table if one shows up).
Enum values are stored as names (`ECameraSettingsPreset` + `CameraSettingsPreset_Custom`). Enum-typed `IntProperty` exists in RocketRP (uint-backed enums) - same bytes as int.
**Default values are omitted** (UE style): e.g. the Steam `Camera` struct has no Pitch/Distance, Epic has. So copy whole objects; never merge property-wise.
Struct names seen: ProductInstanceID, UniqueNetId, SceNpId, OnlineProductData, LoadoutTeamPaint, ProfileCameraSettings, ProfileCameraInputSettings, ClubColorSet, CustomMatchSettings, Tour*Settings, EngagementEventNotificationData. All were plain prop lists.

## 5. Tab -> object mapping (what `apply.py` uses)
Profile objects live in `Profile_TA.SaveObjects` (first `Profile_TA` = primary profile; a second "Player 2" splitscreen profile exists on Steam). Global objects occur once.
| tab | object(s) | scope | key properties |
|---|---|---|---|
| camera | ProfileCameraSave_TA | profile | `Camera{FOV,Height,Pitch,Distance,Stiffness,SwivelSpeed,TransitionSpeed,FreeLookSpeed}`, bInvertSwivelPitch, bUseBallCamIndicator, bEnableCameraShake, bReplayScorerView, bPrefersSecondaryCamera, CameraSettingsPreset, PrespawnLerpSpeed, CameraKBM/CameraController{FreeLookSpeed,bInvertSwivelPitch} |
| audio | SoundSettingsSave_TA | global | Master/Sound/Music/GameplayMusic/Ambient/Crowd/VoiceVolume, bMuteOnFocusLost, MusicStingersSetting |
| gameplay | GameplaySettingsSave_TA + ProfileGameplaySave_TA | global + profile | bForceDefaultColors, QuickChatFilter, EffectIntensity, UIScale, ... ; bMetric, HUDMessageThreshold |
| controls | ProfileControlsSave_TA, ProfileGamepadSave_TA, ProfilePCSave_TA | profile | ForceFeedback*; GamepadBindings[], DodgeInputThreshold, SteeringSensitivity, AirControlSensitivity, ControllerDeadzone; PCBindings[] (Action,Key,AxisSign,PressType,Speed,bRequired,Remappable) |
| video | VideoSettingsSavePC_TA | global | WindowMode, Resolution, MaxFPS, VideoOptions[{Id,Value}], bShow* |
| chat | ProfileQuickChatSave_TA | profile | QuickChatBindings[str] |
| loadout | ProfileLoadoutSave_TA | profile | **not supported**: LoadoutSets/EquippedLoadoutSet are indices into the save's own object graph (LoadoutSet_TA/Loadout_TA/OnlineProduct_TA); copying needs graph remap |
Mouse sensitivity, keyboard binds beyond PCBindings and detailed graphics live in `TAInput.ini` / `TASystemSettings.ini`, not in the save.

## 6. Pitfalls
- Defaults omitted -> replace whole object (what apply does); object in dst keeps its table index, so no re-indexing needed for same-type swaps.
- ObjectProperty inside a copied object would point into the source graph; apply refuses these.
- BoolProperty size is 0 but a byte follows; ByteProperty/StructProperty size excludes the name string before it.
- AES pad: zero-fill to 16 after the type table; recompute CRC after encrypting.
- Table filepos is blob-relative +4, not absolute; recompute for every object on write.
- Floats stored as f32; Python round-trips fine (no NaNs observed).
- Per-save differences: Steam objects 8181, Epic 155/1680; Epic saves lack e.g. ControllerDeadzone in some profiles (omitted default).
- Same-dir backups (`_1`, `_2`) not touched. Game must be closed when replacing a save; Steam/Epic cloud sync behaviour and whether the game accepts rewritten saves are still untested (needs a throwaway account).
