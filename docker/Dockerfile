FROM rust:1-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends \
      gcc-mingw-w64-x86-64 xvfb xauth libgl1-mesa-dri libegl1 libgl1 \
      libxkbcommon-x11-0 libxcursor1 libxrandr2 libxi6 libx11-xcb1 xdotool \
    && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-pc-windows-gnu && rustup component add clippy
ENV CARGO_TARGET_DIR=/target CARGO_BUILD_JOBS=3 LIBGL_ALWAYS_SOFTWARE=1
WORKDIR /src
