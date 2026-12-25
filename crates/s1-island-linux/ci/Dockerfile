# Local stand-in for the ubuntu-24.04 CI runner: builds the island spike and runs ci/matrix.sh.
# GNOME's compositor (mutter 46) and KDE's (kwin 5.27) both run headless here.
#   docker build -t faustian-s1-island-linux crates/s1-island-linux/ci
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -q && apt-get install -yq --no-install-recommends \
      ca-certificates curl build-essential pkg-config \
      libfontconfig-dev libfreetype-dev libwayland-dev libxkbcommon-x11-dev \
      libxcb1-dev libx11-xcb-dev libgtk-3-dev libwebkit2gtk-4.1-dev \
      libvulkan1 mesa-vulkan-drivers libgl1-mesa-dri \
      xvfb xwayland x11-apps x11-utils x11-xserver-utils xdotool imagemagick \
      fonts-dejavu-core dbus dbus-x11 at-spi2-core \
      mutter kwin-x11 kwin-wayland \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 -c clippy,rustfmt
WORKDIR /work
