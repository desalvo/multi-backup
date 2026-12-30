# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS builder
WORKDIR /build
ARG GITHUB_SHA=local
ARG GITHUB_REF=refs/heads/local
ENV GITHUB_SHA=${GITHUB_SHA} GITHUB_REF=${GITHUB_REF}
COPY rust/ rust/
COPY rust-server/ rust-server/
COPY packaging/linux/age-helper/age-sigsum-key.pub packaging/linux/age-helper/age-sigsum-key.pub
RUN cargo build --locked --manifest-path rust-server/Cargo.toml --release

# Optional LXC appliance build; not part of the OCI runtime image.
FROM builder AS lxc-builder
# Bookworm's updated archive keyring includes Trixie signing keys.
RUN apt-get update && apt-get install -y --no-install-recommends debian-archive-keyring && rm -rf /var/lib/apt/lists/*
RUN cargo build --locked --manifest-path rust/Cargo.toml --release --bin multi-backup-native --target-dir /build/rust-server/target

COPY deploy/lxc/allowlist.rs /build/lxc-allowlist.rs
RUN rustc --edition=2021 --test /build/lxc-allowlist.rs -o /tmp/lxc-allowlist-tests && /tmp/lxc-allowlist-tests \
    && rustc --edition=2021 -O /build/lxc-allowlist.rs -o /build/rust-server/target/release/multi-backup-net-allowlist

FROM builder AS offline-wheel
RUN apt-get update && apt-get install -y --no-install-recommends python3 curl
ARG TARGETARCH
COPY scripts/early/pillow_rc.py scripts/early/pillow.json scripts/early/PILLOW-NOTICE.txt /build/offline/
RUN python3 /build/offline/pillow_rc.py "debian12-$TARGETARCH" /build/wheel

FROM debian:bookworm-slim
COPY --from=offline-wheel /build/wheel/ /usr/share/multi-backup-server/offline/
ARG GITHUB_SHA=local
LABEL org.opencontainers.image.revision="${GITHUB_SHA}"
RUN apt-get update && apt-get install -y --no-install-recommends age ca-certificates tini \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd -g 10001 multi-backup && useradd -u 10001 -g 10001 -M -s /usr/sbin/nologin multi-backup \
    && mkdir -p /data && chown 10001:10001 /data
COPY --from=builder /build/rust-server/target/release/multi-backup-server /usr/local/bin/multi-backup-server
USER 10001:10001
EXPOSE 8080
VOLUME ["/data"]
ENV MULTI_BACKUP_BIND=0.0.0.0:8080 MULTI_BACKUP_DATA_ROOT=/data/backups MULTI_BACKUP_EXPORT_ROOT=/data/exports
ENTRYPOINT ["/usr/bin/tini","--","/usr/local/bin/multi-backup-server"]
