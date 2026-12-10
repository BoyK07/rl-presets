#!/usr/bin/env bash
# Runs inside the container: renders every scene to /src/docs/screenshots (or $1).
set -e
OUT="${1:-/src/docs/screenshots}"
mkdir -p "$OUT"
cd /src
cargo build --features screenshot --bin rl-presets --example fixture
FX=/tmp/fx; EMPTY=/tmp/fx-empty
/target/debug/examples/fixture "$FX" >/dev/null
rm -rf "$EMPTY"; mkdir -p "$EMPTY/data" "$EMPTY/rl/TAGame"
shoot() { # name page scene [preset] [root-dir]
  local name="$1" page="$2" scene="$3" root="${5:-$FX}"
  rm -rf /tmp/fxrun "$OUT/$name.png"; cp -a "$root" /tmp/fxrun
  RLP_DATA_DIR=/tmp/fxrun/data RLP_RL_ROOT=/tmp/fxrun/rl/TAGame RLP_PAGE="$page" RLP_SCENE="$scene" RLP_PRESET="${4:-comp-setup}" \
    RLP_SCREENSHOT="$OUT/$name.png" timeout 60 xvfb-run -a -s "-screen 0 1280x800x24" /target/debug/rl-presets > /tmp/shot.log 2>&1 || { echo "FAILED $name"; tail -5 /tmp/shot.log; }
}
shoot 01-empty presets "" comp-setup "$EMPTY"
shoot 02-presets-camera presets camera
shoot 03-unsaved presets dirty
shoot 04-audio presets audio
shoot 05-controls presets controls
shoot 06-video presets video clean-video
shoot 07-new-step1 presets new1
shoot 08-new-step2 presets new2
shoot 09-apply-step1 presets apply1
shoot 10-apply-step2 presets apply2
shoot 11-apply-step3 presets apply3
RLP_FAKE_RL_RUNNING=1 shoot 12-apply-step3-running presets apply3running
shoot 13-apply-result presets result
RLP_FAKE_STEAM="76561198012345678=BoySteam" shoot 14-accounts accounts synced
shoot 15-backups backups ""
shoot 16-backups-open backups open
ls -la "$OUT"
