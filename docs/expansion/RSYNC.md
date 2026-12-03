# rsync — native SSH transport candidate

IT: Profilo privato host, port, user, identity_file, known_hosts_file, remote_file assoluto esatto, ram_stage privata Linux su ramfs o tmpfs noswap. B-In/R-In tramite rsync reale, OpenSSH senza proxy o agent forwarding, host key fissata. Staging esclusivamente RAM non swappabile, limite file imposto anche RLIMIT_FSIZE; SHA/byte attestati e age autenticato. Scope 8 MiB dati/16 MiB ciphertext. Nessun fallback daemon non cifrato, shell remota arbitraria, scrittura o cancellazione. B-Out/R-Out Planned: richiedono pubblicazione atomica create-only remota. Accesso personale autorizzato, retention locale. Field test dedicato necessario.

EN: Private exact SSH host/user/port, key and known_hosts, remote file and Linux owner-private ramfs or tmpfs noswap. Real rsync, strict SSH identity, file-size rlimit, pinned SHA and bytes; only RAM plaintext staging. 8/16 MiB. No unencrypted daemon, remote write/delete or fallback. B-Out/R-Out remain Planned until safe atomic create-only publication. Real field test pending.

Lab evidence: 47125124802 PASS real rsync over OpenSSH with non-swappable ramfs staging, B-In/R-In, negative host/hash/age/duplicate checks and no remaining staged file. B-Out/R-Out and daemon still Planned.

## B-Out/R-Out candidate

IT: Profilo aggiunge remote_parent_dev e remote_parent_ino, directory remota canonica owner-only 0700, SSH con bash, GNU coreutils e rsync. Crea staging remoto esclusivo, verifica contenuto, usa ln -T atomico (mai --ignore-existing come protezione), rilettura rsync indipendente; elimina solo staging appena creato dopo verifica. In caso di errore lascia residui da riconciliare; non tocca oggetti finali esistenti. R-Out plaintext sul target esplicito, non su disco locale. Account dedicato fidato, niente scrittori esterni ostili con lo stesso UID. EN: Exact remote parent device/inode and owner-only mode, fixed SSH control, native rsync transfer, atomic hardlink no-clobber publication, independent readback, cleanup only the newly created staging file after verification. No arbitrary remote commands or daemon fallback. Field acceptance pending.

Four-role acceptance: 47130807024 PASS real rsync, pinned dedicated remote parent, atomic exclusive publication and independent readback. Daemon, external hostile same-account writers, other platforms and large-file scope remain unqualified.
