#!/usr/bin/env bash
# Runs inside the container: frame timing while the mouse wheel scrolls (xdotool button 4/5 under Xvfb).
# usage: scrollbench.sh [opt-level] [scene] [page]   e.g. scrollbench.sh 3 controls presets
set -e
OPT="${1:-z}"; SCENE="${2:-controls}"; PAGE="${3:-presets}"
cd /src
export CARGO_TARGET_DIR=/target/bench-$OPT CARGO_PROFILE_RELEASE_OPT_LEVEL="$OPT"
cargo build --release --bin rl-presets --example fixture 2>&1 | tail -1
FX=/tmp/fx-bench
$CARGO_TARGET_DIR/release/examples/fixture $FX >/dev/null
export RLP_DATA_DIR=$FX/data RLP_RL_ROOT=$FX/rl/TAGame RLP_PAGE=$PAGE RLP_SCENE=$SCENE RLP_PRESET=comp-setup RLP_FRAME_STATS=1
ls -l $CARGO_TARGET_DIR/release/rl-presets | awk '{print "linux binary bytes:", $5}'
xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
  '"$CARGO_TARGET_DIR"'/release/rl-presets 2> /tmp/stats.log &
  sleep 4
  xdotool mousemove 700 450
  sleep 2
  # 8 s of wheel: 10 notches/s down, then up
  xdotool click --repeat 40 --delay 100 5
  xdotool click --repeat 40 --delay 100 4
  sleep 2
  kill %1
' || true
echo "scene=$SCENE page=$PAGE opt=$OPT"; cat /tmp/stats.log
