# Linux image of the gates of rt. Every download is pinned in scripts/fetch-pinned.sh with its SHA-256;
# Debian packages come from one snapshot.debian.org date, so a rebuild gets the same versions.
FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0

ARG SNAPSHOT=20261201T000000Z
ENV DEBIAN_FRONTEND=noninteractive

RUN printf 'deb [check-valid-until=no] http://snapshot.debian.org/archive/debian/%s trixie main\n' "$SNAPSHOT" \
      > /etc/apt/sources.list \
 && printf 'deb [check-valid-until=no] http://snapshot.debian.org/archive/debian-security/%s trixie-security main\n' \
      "$SNAPSHOT" >> /etc/apt/sources.list \
 && mv /etc/apt/sources.list.d/debian.sources /etc/apt/debian.sources.unused \
 && apt-get -o Acquire::Retries=5 update \
 && apt-get install -y --no-install-recommends \
      bash ca-certificates curl git xz-utils \
      build-essential cmake ninja-build musl-dev pkg-config \
      gcc-x86-64-linux-gnu gcc-aarch64-linux-gnu libc6-dev-amd64-cross libc6-dev-arm64-cross \
      shellcheck qemu-user-static python3 python3-yaml wrk nghttp2-client \
      gdb lldb linux-perf openssl zstd \
      unzip fonts-liberation libasound2t64 libatk-bridge2.0-0t64 libatk1.0-0t64 libatspi2.0-0t64 libcairo2 libcups2t64 \
      libdbus-1-3 libexpat1 libgbm1 libnspr4 libnss3 libpango-1.0-0 libudev1 libx11-6 libxcb1 libxcomposite1 \
      libxdamage1 libxext6 libxfixes3 libxkbcommon0 libxrandr2 libgtk-3-0t64 libx11-xcb1 libxt6t64 \
 && apt-get clean

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:/usr/local/bin:$PATH
COPY scripts/fetch-pinned.sh /usr/local/bin/fetch-pinned.sh

RUN set -eu; \
    init=$(fetch-pinned.sh rustup-init /opt/pinned); chmod +x "$init"; \
    "$init" -y --no-modify-path --profile minimal --default-toolchain none; \
    rustup toolchain install 1.98.0 --profile minimal --component rustfmt,clippy,llvm-tools-preview,rust-src \
      --target x86_64-unknown-linux-gnu,x86_64-unknown-linux-musl,aarch64-unknown-linux-gnu,aarch64-unknown-linux-musl; \
    rustup toolchain install nightly-2026-08-26 --profile minimal --component miri,llvm-tools,rust-src; \
    rustup default 1.98.0; \
    for tool in sccache actionlint; do \
      archive=$(fetch-pinned.sh "$tool" "/opt/pinned/$tool"); \
      tar -xzf "$archive" -C "/opt/pinned/$tool"; \
      find "/opt/pinned/$tool" -type f -name "$tool" -exec install -m 0755 {} /usr/local/bin/ \; ; \
    done

# The browsers of the tests.
RUN set -eu; \
    archive=$(fetch-pinned.sh chromium /opt/pinned/chromium); \
    unzip -q "$archive" -d /opt/chromium; rm "$archive"; \
    ln -s "$(find /opt/chromium -type f -name chrome)" /usr/local/bin/chromium; \
    archive=$(fetch-pinned.sh firefox /opt/pinned/firefox); \
    tar -xJf "$archive" -C /opt; rm "$archive"; \
    ln -s /opt/firefox/firefox /usr/local/bin/firefox

# The conformance suite of HTTP/2. The other machines run it through QEMU, with the C library of the cross compiler.
RUN set -eu; \
    archive=$(fetch-pinned.sh h2spec /opt/pinned/h2spec); \
    tar -xzf "$archive" -C /usr/local/bin h2spec; rm "$archive"

# The screen of the windows of VS Code, in memory. It is after the rest so that the layers before it stay as they were.
RUN apt-get install -y --no-install-recommends xvfb xauth libxkbfile1 \
 && apt-get clean

ENV SCCACHE_DIR=/sccache
WORKDIR /work
