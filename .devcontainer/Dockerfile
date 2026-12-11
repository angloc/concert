FROM python:3.13-bookworm
ENV DEDICATED_ENVIRONMENT=1
ENV PATH="/root/.cargo/bin:${PATH}"
ARG RUSTUP_VERSION=1.29.3
RUN set -eu; \
    url="https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/x86_64-unknown-linux-gnu/rustup-init"; \
    curl -fsSL "$url" -o /tmp/rustup-init; \
    (cd /tmp && curl -fsSL "$url.sha256" | sha256sum -c -); \
    chmod +x /tmp/rustup-init; \
    /tmp/rustup-init -y --no-modify-path --default-toolchain none; \
    rm /tmp/rustup-init
WORKDIR /workspace
COPY Makefile pyproject.toml uv.lock .python-version .node-version ./
COPY baseline/package.json baseline/package-lock.json baseline/
COPY benchmarks/rust-toolchain.toml benchmarks/
RUN make install
