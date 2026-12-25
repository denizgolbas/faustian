# Local stand-in for the s1-wpe-probe CI job: the same pinned Debian trixie image and packages.
# Ubuntu 24.04 and 26.04 have no WPE WebKit packages (spikes/wsy7bt/RAPOR.md), Debian does.
#   docker build -t faustian-s1-wpe-probe -f crates/s1-wpe-probe/ci/Dockerfile crates/s1-wpe-probe/ci
FROM debian:trixie@sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c
COPY packages.txt /tmp/packages.txt
RUN apt-get update -q \
 && xargs -a /tmp/packages.txt apt-get install -yq --no-install-recommends \
 && rm -rf /var/lib/apt/lists/*
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 -c clippy -c rustfmt
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /work
