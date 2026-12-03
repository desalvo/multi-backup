# Btrfs — native snapshot send candidate

IT: Profilo privato con provider `btrfs`, path canonico, UUID filesystem, UUID e ID subvolume, proprietà nativa ro=true. `snapshot-stream-backup` usa btrfs send --proto 1 full, verifica identità prima/dopo, lunghezza e SHA indipendenti, age senza spool in chiaro. B-Out/R-In/R-Out e incrementali ancora da implementare; receive deve isolare i flussi nativi fidati. Nessuna creazione/rimozione automatica di subvolume. Accesso amministrativo/delegato.

EN: Private canonical readonly subvolume, filesystem/subvolume UUID and ID; native full protocol-1 send and pinned length/SHA into age, no plaintext spool, publish only after successful exit and identity recheck. Receive and incrementals pending; trusted streams and isolated destination required. No automated subvolume deletion.

Lab evidence: CI 47123349452 Btrfs job passed actual source/destination image-backed filesystems, full native send and independent receive with content, permission and hardlink checks. This qualifies the bounded B-In lab, not a plugin-native R-Out.
