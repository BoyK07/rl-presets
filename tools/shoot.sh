#!/usr/bin/env bash
# Screenshot helper: shoot.sh <exe> <fixture-dir> <out.png> [page] [scene] [wait-seconds]
# The window is placed off-screen (RLP_WINDOW_POS) and captured with PrintWindow, so nothing shows on the desktop.
set -e
EXE="$1"; FX="$2"; OUT="$3"; PAGE="${4:-presets}"; SCENE="${5:-}"; WAIT="${6:-4}"
win() { cygpath -w "$1"; }
export RLP_DATA_DIR="$(win "$FX/data")" RLP_RL_ROOT="$(win "$FX/rl/TAGame")" RLP_WINDOW_POS="-3000,-3000" RLP_PAGE="$PAGE" RLP_SCENE="$SCENE" RLP_PRESET="${RLP_PRESET:-comp-setup}"
powershell -NoProfile -File "$(dirname "$0")/shot.ps1" -Exe "$(win "$EXE")" -Out "$(win "$OUT")" -Wait "$WAIT"
