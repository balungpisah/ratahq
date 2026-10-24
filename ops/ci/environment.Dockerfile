FROM ubuntu:24.04@sha256:534baea6a22c03a63003dbc8dbe78fe34bc0d7e595d9a9dc9834884ff530eb55

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    bash build-essential ca-certificates curl docker.io docker-buildx docker-compose-v2 \
    fuse-overlayfs git gnupg gzip iptables jq libbz2-1.0 libdigest-sha-perl libffi8 libffi-dev \
    liblzma5 libncurses6 libreadline8 libsqlite3-0 libssl-dev libtinfo6 locales nodejs \
    openssh-client perl pkg-config procps python3 python3-pip python3-venv ripgrep \
    sudo tar unzip xz-utils zlib1g \
    && rm -rf /var/lib/apt/lists/* \
    && if id ubuntu >/dev/null 2>&1; then userdel -r ubuntu; fi \
    && useradd --uid 1000 --user-group --create-home --shell /bin/bash ci \
    && printf 'ci ALL=(ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/ci \
    && chmod 440 /etc/sudoers.d/ci \
    && locale-gen en_US.UTF-8 \
    && node --version

COPY rustup-trust-pins.json /tmp/rustup-trust-pins.json
RUN python3 -c 'import json; p=json.load(open("/tmp/rustup-trust-pins.json"))["rustup_init"]; print(p["url"]); print(p["sha256"])' > /tmp/rustup-pin \
    && url=$(sed -n '1p' /tmp/rustup-pin) \
    && digest=$(sed -n '2p' /tmp/rustup-pin) \
    && curl --fail --silent --show-error --location "$url" -o /usr/local/bin/rustup \
    && printf '%s  /usr/local/bin/rustup\n' "$digest" | sha256sum --check \
    && chmod 755 /usr/local/bin/rustup \
    && for tool in cargo rustc rustfmt cargo-fmt cargo-clippy clippy-driver rustdoc; do ln -s rustup "/usr/local/bin/$tool"; done \
    && rm /tmp/rustup-trust-pins.json /tmp/rustup-pin

COPY start-isolated-docker /usr/local/bin/start-isolated-docker
RUN chmod 755 /usr/local/bin/start-isolated-docker
ENV LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 \
    RUSTUP_HOME=/home/ci/.rustup CARGO_HOME=/home/ci/.cargo \
    PATH=/home/ci/.cargo/bin:$PATH
USER ci
RUN rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy \
    && rustup default 1.97.1 \
    && cargo install --locked --version 0.22.2 cargo-audit \
    && rustc --version \
    && cargo --version \
    && cargo audit --version
