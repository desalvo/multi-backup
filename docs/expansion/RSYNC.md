# rsync — native SSH transport candidate

IT: Profilo privato host, port, user, identity_file, known_hosts_file, remote_file assoluto esatto, ram_stage privata Linux su ramfs o tmpfs noswap. B-In/R-In tramite rsync reale, OpenSSH senza proxy o agent forwarding, host key fissata. Staging esclusivamente RAM non swappabile, limite file imposto anche RLIMIT_FSIZE; SHA/byte attestati e age autenticato. Scope 8 MiB dati/16 MiB ciphertext. Nessun fallback daemon non cifrato, shell remota arbitraria, scrittura o cancellazione. B-Out/R-Out Planned: richiedono pubblicazione atomica create-only remota. Accesso personale autorizzato, retention locale. Field test dedicato necessario.

EN: Private exact SSH host/user/port, key and known_hosts, remote file and Linux owner-private ramfs or tmpfs noswap. Real rsync, strict SSH identity, file-size rlimit, pinned SHA and bytes; only RAM plaintext staging. 8/16 MiB. No unencrypted daemon, remote write/delete or fallback. B-Out/R-Out remain Planned until safe atomic create-only publication. Real field test pending.

Lab evidence: 47125124802 PASS real rsync over OpenSSH with non-swappable ramfs staging, B-In/R-In, negative host/hash/age/duplicate checks and no remaining staged file. B-Out/R-Out and daemon still Planned.
