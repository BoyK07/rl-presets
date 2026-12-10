# Dev container

Everything that compiles, tests or renders runs in Docker (this is a game PC; nothing may open a window on the host).

```
export MSYS_NO_PATHCONV=1
docker/run.sh cargo test
docker/run.sh cargo clippy --all-targets -- -D warnings
docker/run.sh cargo clippy --target x86_64-pc-windows-gnu -- -D warnings
docker/run.sh cargo build --release --target x86_64-pc-windows-gnu   # exe lands in the rlp-target volume
docker/run.sh bash docker/shots.sh                                   # screenshots into docs/screenshots/
```

`run.sh` builds the image on first use and limits it to 3 CPUs / 5 GB. Cargo registry and `CARGO_TARGET_DIR=/target` live in named volumes (`rlp-cargo-registry`, `rlp-target`), never in the host `target/`.
Screenshots use the `screenshot` feature (`RLP_SCREENSHOT=<png>`) under `xvfb-run`, with `RLP_RL_ROOT` / `RLP_DATA_DIR` pointing at a fixture built by `examples/fixture.rs`.
