#!/usr/bin/env bash
# Executed only in a disposable --network none container.
set -euo pipefail
mode="$1"
test "$(id -u)" = 0
test -f /.dockerenv
root=/mb-cyrus-ci
mkdir -p "$root"
chmod 755 "$root"
install -d -o cyrus -g "$(id -gn cyrus)" -m0700 "$root/private"
if [[ "$mode" == source ]]; then
    data="$root/private/original"
    install -d -o cyrus -g "$(id -gn cyrus)" -m0700 "$data" "$data/state" "$data/spool"
    printf '%s\n' 'ci-only-password' | saslpasswd2 -p -c -f "$root/sasldb" -u mb.test cyrus
    chown cyrus:"$(id -gn cyrus)" "$root/sasldb"; chmod 0600 "$root/sasldb"
    printf '%s\n' 'ci-only-password' | saslpasswd2 -p -c -f "$root/sasldb" -u mb.test mbuser
    chown cyrus:"$(id -gn cyrus)" "$root/sasldb"; chmod 0600 "$root/sasldb"
elif [[ "$mode" == restore ]]; then
    data="$root/private/recovered"
    runuser -u cyrus -- python3 /usr/local/bin/cyrus-cold.py restore --archive "$root/private/input.tar" --destination "$data" --max-bytes 1073741824
else exit 1; fi
# Use a same-version instance with explicitly different data paths.
cat > "$root/imapd.conf" <<EOF
configdirectory: $data/state
partition-default: $data/spool
defaultpartition: default
servername: mb.test
admins: cyrus
sasl_pwcheck_method: auxprop
sasl_auxprop_plugin: sasldb
sasl_sasldb_path: $root/sasldb
sasl_mech_list: PLAIN
allowplaintext: yes
virtdomains: off
unixhierarchysep: yes
altnamespace: no
EOF
cat > "$root/cyrus.conf" <<'EOF'
START {
  recover cmd="/usr/lib/cyrus/bin/ctl_cyrusdb -r"
}
SERVICES {
  imap cmd="/usr/lib/cyrus/bin/imapd" listen="127.0.0.1:1143" prefork=0
}
EOF
chmod 644 "$root"/{imapd,cyrus}.conf
# Debian/Ubuntu makedirs reads CONF from /etc/default/cyrus-imapd,
# not the positional argument in this package build. This is a disposable
# container, so install the isolated configuration at its standard path.
install -m0644 "$root/imapd.conf" /etc/imapd.conf
printf '\nCONF=/etc/imapd.conf\nCYRUSOPTFILESYS=0\n' >> /etc/default/cyrus-imapd
/usr/lib/cyrus/bin/makedirs
test -d "$data/state/db" && test -d "$data/state/proc" && test -d "$data/spool/stage."
# Collect syslog in a minimal container, where no systemd journal exists.
python3 -u - "$root/syslog" <<'PY' &
import os
import socket
import sys
if os.path.lexists("/dev/log"):
    os.unlink("/dev/log")
with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as sock:
    sock.bind("/dev/log")
    os.chmod("/dev/log", 0o666)
    with open(sys.argv[1], "w") as log:
        while True:
            log.write(sock.recv(65536).decode(errors="replace") + "\n")
            log.flush()
PY
logger=$!
for _ in {1..20}; do [[ -S /dev/log ]] && break; sleep .1; done
test -S /dev/log
CYRUS_VERBOSE=1 /usr/sbin/cyrmaster -D -C "$root/imapd.conf" -M "$root/cyrus.conf" -p "$root/master.pid" > "$root/master.log" 2>&1 &
master=$!
cleanup(){
    kill -TERM "$master" 2>/dev/null || :
    wait "$master" || :
    kill "$logger" 2>/dev/null || :
    wait "$logger" || :
    cat "$root/master.log" "$root/syslog" >&2 || :
}
trap cleanup EXIT
python3 /usr/local/bin/cyrus-imap-fixture.py "$mode" "$root"
kill -TERM "$master"
wait "$master" || :
kill "$logger" 2>/dev/null || :
wait "$logger" || :
rm -f /dev/log
trap - EXIT
# No live writer may remain; fail closed if master did not shut down children.
for _ in {1..20}; do
    if ! pgrep -u cyrus -x imapd >/dev/null; then break; fi
    sleep 1
done
! pgrep -u cyrus -x imapd >/dev/null
if [[ "$mode" == source ]]; then
    runuser -u cyrus -- python3 /usr/local/bin/cyrus-cold.py export --config "$root/imapd.conf" --instance cyrus-fixture --output "$root/private/output.tar" --offline-attested
fi
