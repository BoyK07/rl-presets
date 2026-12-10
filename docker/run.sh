#!/usr/bin/env bash
# Runs a command inside the dev container: docker/run.sh <cmd...>
# From Git Bash use: MSYS_NO_PATHCONV=1 docker/run.sh cargo test
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if command -v cygpath >/dev/null; then ROOT="$(cygpath -m "$ROOT")"; fi
IMAGE=rl-presets-dev
if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  docker build -t "$IMAGE" "$ROOT/docker"
fi
exec docker run --rm --cpus=3 --memory=5g \
  -v "$ROOT:/src" \
  -v rlp-cargo-registry:/usr/local/cargo/registry \
  -v rlp-target:/target \
  -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS=3 \
  "$IMAGE" "$@"
