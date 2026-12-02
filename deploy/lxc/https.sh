#!/usr/bin/env bash
# LXC-only HTTPS termination. Keep the Rust backend on loopback.
set -euo pipefail
umask 077
conf=/etc/multi-backup
check() {
  [[ "$(id -u)" == 0 ]] || { echo "Run as root inside the CT." >&2; exit 1; }
  command -v nginx >/dev/null
  command -v openssl >/dev/null
}
# Strict host and CIDR character checks prevent nginx config injection.
host_san() {
  local host="$1" part
  if [[ "$host" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    IFS=. read -r -a parts <<< "$host"
    for part in "${parts[@]}"; do [[ ${#part} -le 3 && $((10#$part)) -le 255 ]] || return 1; done
    printf 'IP:%s\n' "$host"
  elif [[ ${#host} -le 253 && "$host" =~ ^[a-zA-Z0-9]([a-zA-Z0-9.-]*[a-zA-Z0-9])?$ && "$host" != *..* ]]; then
    printf 'DNS:%s\n' "$host"
  else return 1; fi
}
prepare() {
  local dir="$1" mode="${2:-https}" host san cidrs certmode crt key net
  [[ "$mode" == https || "$mode" == http ]] || exit 1
  mkdir -m0700 "$dir"
  printf '%s\n' "$mode" > "$dir/mode"
  if [[ "$mode" == http ]]; then
    echo "HTTP is for a trusted external TLS-terminating reverse proxy only."
    read -r -p 'Public HTTPS DNS name or IPv4 (browser URL): ' host
  else
    read -r -p 'DNS name or IPv4 of CT (browser URL): ' host
  fi
  host="${host,,}"
  san="$(host_san "$host")" || { echo "Invalid host." >&2; exit 1; }
  printf 'https://%s\n' "$host" > "$dir/origin"
  printf '%s\n' "$host" > "$dir/host"
  if [[ "$mode" == http ]]; then
    echo "Enter ONLY the trusted reverse proxy source IP(s), e.g. 192.168.10.5/32 fd00::5/128."
    read -r -p 'Trusted proxy IP CIDRs (no ANY): ' cidrs
  else
    echo "Enter allowed client networks, e.g. 192.168.10.0/24 10.1.0.5/32 fd00::/64."
    read -r -p 'Allowed CIDRs (or type ANY explicitly): ' cidrs
  fi
  [[ -n "$cidrs" ]] || { echo "An explicit access policy is required." >&2; exit 1; }
  if [[ "$cidrs" == ANY ]]; then
    [[ "$mode" == https ]] || { echo "HTTP requires explicit trusted proxy IPs." >&2; exit 1; }
    printf '%s\n' 'allow all;' > "$dir/access.conf"
  else
    read -r -a networks <<< "$cidrs"
    for net in "${networks[@]}"; do
      [[ "$net" =~ ^[0-9a-fA-F:.]+/[0-9]{1,3}$ ]] || { echo "Invalid CIDR." >&2; exit 1; }
      if [[ "$mode" == http ]]; then
        # Exact IPv4/IPv6 proxy addresses only, no broad network trust.
        if [[ "$net" == *:* ]]; then [[ "$net" == */128 ]] || exit 1
        else [[ "$net" == */32 ]] || exit 1; fi
      fi
      printf 'allow %s;\n' "$net"
    done > "$dir/access.conf"
    printf 'deny all;\n' >> "$dir/access.conf"
  fi
  # Validate network policy before generating irreversible storage/credentials.
  printf 'events {}\nhttp { server { listen 127.0.0.1:19444; include %s/access.conf; } }\n' "$dir" > "$dir/access-check.conf"
  nginx -t -c "$dir/access-check.conf"
  rm -f "$dir/access-check.conf"
  if [[ "$mode" == http ]]; then return 0; fi
  read -r -p 'Certificate [self-signed / import] (default self-signed): ' certmode
  case "${certmode:-self-signed}" in
    self-signed)
      openssl req -x509 -newkey rsa:3072 -sha256 -nodes -days 365 \
        -subj "/CN=$host" -addext "subjectAltName=$san" \
        -keyout "$dir/tls.key" -out "$dir/tls.crt" >/dev/null 2>&1 ;;
    import)
      read -r -p 'Certificate chain PEM path: ' crt
      read -r -p 'Unencrypted private key PEM path: ' key
      [[ -f "$crt" && -f "$key" ]] || exit 1
      install -m0600 "$crt" "$dir/tls.crt"
      install -m0600 "$key" "$dir/tls.key" ;;
    *) exit 1 ;;
  esac
  case "$san" in
    IP:*) openssl x509 -in "$dir/tls.crt" -noout -checkip "$host" | grep -q 'does match certificate' ;;
    DNS:*) openssl x509 -in "$dir/tls.crt" -noout -checkhost "$host" | grep -q 'does match certificate' ;;
  esac
  openssl x509 -in "$dir/tls.crt" -checkend 0 -noout
  cmp <(openssl x509 -in "$dir/tls.crt" -pubkey -noout) <(openssl pkey -in "$dir/tls.key" -pubout)
  chmod 0600 "$dir/tls.key" "$dir/tls.crt"
}
# Render in an isolated candidate directory; nginx validation catches malformed
# CIDRs before replacing live configuration. Recovery approval is NEVER injected.
render() {
  local dir="$1" host gate mode listen tls_guard
  mode="$(cat "$dir/mode")"
  case "$mode" in
    https)
      listen="listen 443 ssl default_server;
    listen [::]:443 ssl default_server;
    ssl_certificate $dir/tls.crt;
    ssl_certificate_key $dir/tls.key;
    ssl_protocols TLSv1.2 TLSv1.3;"
      tls_guard="" ;;
    http)
      listen="listen 80 default_server;
    listen [::]:80 default_server;"
      # Do not accept direct browser HTTP or any proxy lacking TLS termination.
      # Source IP is additionally enforced by access.conf (no real_ip trust).
      tls_guard='if ($http_x_forwarded_proto != "https") { return 403; }' ;;
    *) exit 1 ;;
  esac
  host="$(cat "$dir/host")"
  host_san "$host" >/dev/null
  gate="$(cat "$conf/secrets/private-gate")"
  [[ "$gate" =~ ^[a-fA-F0-9]{64}$ ]] || exit 1
  cat > "$dir/site.conf" <<EOF
server {
    $listen
    server_name $host;
    $tls_guard
    server_tokens off;
    if (\$host != "$host") { return 421; }
    include $dir/access.conf;
    location = /healthz { return 404; }
    location = /readyz { return 404; }
    location /api/agents/ { return 404; }
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Host \$host;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header X-Forwarded-For \$remote_addr;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header Forwarded "";
        proxy_set_header X-MB-Trusted-HTTPS-Proxy "";
        proxy_set_header X-Multi-Backup-Private-Gate "$gate";
        proxy_set_header X-Multi-Backup-Recovery-Authorization \$http_x_multi_backup_recovery_authorization;
        proxy_read_timeout 300s;
        client_max_body_size 32m;
        proxy_request_buffering off;
        proxy_buffering off;
    }
}
EOF
  chmod 0600 "$dir/site.conf"
}
activate() {
  local prepared="$1" target old link=/etc/nginx/sites-enabled/multi-backup candidate
  # All path components are generated locally; no spaces or config metacharacters.
  target="$(mktemp -d "$conf/https.XXXXXXXX")"
  install -m0600 "$prepared"/{host,origin,mode,access.conf} "$target/"
  if [[ "$(cat "$target/mode")" == https ]]; then
    install -m0600 "$prepared"/{tls.key,tls.crt} "$target/"
  fi
  render "$target"
  # Validate the candidate in an isolated configuration before switching symlink.
  candidate="$(mktemp /run/multi-backup-nginx.XXXXXXXX)"
  printf 'events {}\nhttp { include %s/site.conf; }\n' "$target" > "$candidate"
  if ! nginx -t -c "$candidate"; then rm -f "$candidate"; rm -rf "$target"; exit 1; fi
  rm -f "$candidate"
  old="$(readlink "$link" || true)"
  [[ ! -e "$link" || -L "$link" ]] || { echo "Unmanaged NGINX site." >&2; exit 1; }
  ln -sfn "$target/site.conf" "$link"
  if ! nginx -t; then
    if [[ -n "$old" ]]; then ln -sfn "$old" "$link"; else rm -f "$link"; fi
    echo "HTTPS activation failed; previous configuration retained." >&2; exit 1
  fi
  if ! systemctl enable --now nginx.service || ! systemctl reload nginx.service; then
    if [[ -n "$old" ]]; then ln -sfn "$old" "$link"; systemctl reload nginx.service || :
    else rm -f "$link"; systemctl disable --now nginx.service || :; fi
    echo "NGINX activation failed; previous configuration restored where possible." >&2; exit 1
  fi
  echo "Public HTTPS origin: $(cat "$target/origin")"
  if [[ "$(cat "$target/mode")" == https ]]; then
    openssl x509 -in "$target/tls.crt" -noout -fingerprint -sha256
    echo "Certificate: $target/tls.crt (verify fingerprint before trusting on client)."
  else
    echo "HTTP port 80 is restricted to configured proxy IPs; TLS MUST terminate at that proxy."
  fi
  # Remove only the previous managed generation after successful reload.
  if [[ "$old" =~ ^/etc/multi-backup/https\.[A-Za-z0-9]+/site\.conf$ && "$old" != "$target/site.conf" ]]; then
    rm -rf -- "${old%/site.conf}"
  fi
}
case "${1:-}" in
  check) check ;;
  prepare) check; [[ $# == 2 || $# == 3 ]]; prepare "$2" "${3:-https}" ;;
  render) check; [[ $# == 2 ]]; render "$2" ;;
  activate) check; [[ $# == 2 ]]; activate "$2" ;;
  configure)
    check
    [[ "$(systemd-detect-virt --container)" == lxc ]] || exit 1
    [[ -f "$conf/server.env" && -f "$conf/secrets/private-gate" ]] || { echo "Run multi-backup-setup in HTTPS mode first." >&2; exit 1; }
    exec 9>/run/lock/multi-backup-setup.lock
    flock -n 9 || exit 1
    stage="$(mktemp -d "$conf/.https-reconfigure.XXXXXXXX")"
    trap 'rm -rf "$stage"' EXIT
    read -r -p 'Listener [https / http] (default https): ' mode
    prepare "$stage/new" "${mode:-https}"
    current="$(sed -n 's/^MULTI_BACKUP_PUBLIC_ORIGIN=//p' "$conf/server.env")"
    [[ "$(cat "$stage/new/origin")" == "$current" && "$current" == https://* ]] || { echo "Keep the existing origin; changing the hostname requires a coordinated manual server migration." >&2; exit 1; }
    activate "$stage/new" ;;
  *) echo "Usage: multi-backup-https configure (HTTPS certificate / HTTP trusted proxy)" >&2; exit 1 ;;
esac
