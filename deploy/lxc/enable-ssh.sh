#!/usr/bin/env bash
# Explicitly enable key-only administration SSH inside a fresh LXC appliance.
set -euo pipefail
umask 077
[[ "$(id -u)" == 0 && "$(systemd-detect-virt --container)" == lxc ]] || { echo "Run inside LXC as root." >&2; exit 1; }
keyfile=/root/.ssh/authorized_keys
[[ -d /root/.ssh && ! -L /root/.ssh && -f "$keyfile" && ! -L "$keyfile" && -s "$keyfile" ]] || { echo "Install your public key in $keyfile first." >&2; exit 1; }
[[ "$(stat -c '%u:%a' /root/.ssh)" == 0:700 && "$(stat -c '%u:%a' "$keyfile")" == 0:600 ]] || { echo "Require root ownership, .ssh mode 0700, authorized_keys mode 0600." >&2; exit 1; }
ssh-keygen -lf "$keyfile" >/dev/null
# ssh-keygen -A never overwrites existing host keys.
ssh-keygen -A
install -d -m0755 /run/sshd
/usr/sbin/sshd -t
settings="$(/usr/sbin/sshd -T)"
for entry in 'passwordauthentication no' 'kbdinteractiveauthentication no' 'allowtcpforwarding local' 'permitopen 127.0.0.1:8080' 'allowusers root'; do
  grep -qx "$entry" <<< "$settings" || { echo "SSH security policy not effective; refusing to enable." >&2; exit 1; }
done
# Restrict the CT firewall to trusted management hosts BEFORE enabling this.
read -r -p 'Enable SSH for your authorized root key? Type ENABLE: ' confirm
[[ "$confirm" == ENABLE ]] || exit 1
systemctl enable --now ssh.service
systemctl is-active --quiet ssh.service
echo "SSH enabled. Verify host key fingerprint from this trusted console:"
ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub
echo "On your workstation: ssh -N -L 127.0.0.1:8080:127.0.0.1:8080 root@CT_IP"
echo "Open http://127.0.0.1:8080; the HTTP backend remains private."
