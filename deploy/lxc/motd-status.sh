#!/bin/sh
# Dynamic MOTD: show only non-secret status.
if [ ! -f /etc/multi-backup/server.env ]; then
  printf '%s\n' 'Multi Backup: NOT configured. Run multi-backup-setup.'
else
  printf '%s\n' 'Multi Backup: configured.'
  sed -n 's/^MULTI_BACKUP_PUBLIC_ORIGIN=/Web: /p' /etc/multi-backup/server.env
fi
printf '%s\n' 'Commands: multi-backup-setup | multi-backup-enable-ssh'
