# Google Cloud Storage — expansion chapter (candidate)

IT: Profilo privato con provider `gcs`, progetto billing, bucket e token OAuth breve in file protetto. B-In/R-In fissano generation, byte/SHA e age; B-Out/R-Out POST JSON API ifGenerationMatch=0 e GET della generazione creata. Limiti 8/16 MiB, separare archive/ e restored/. Retention e versioning gestiti nel bucket; nessuna cancellazione automatica. Compilazione e guard test PASS, GCS reale da collaudare. Nessuna qualifica WORM o ACL.

EN: Private OAuth token and pinned billing project/bucket; generation-matched reads, create-only JSON API insertion with ifGenerationMatch=0, independent generation readback. 8/16 MiB bound; age ciphertext and plaintext recovery namespaces separate. Provider retention policy, no automatic deletion. Compiled and boundary-tested; genuine GCS account acceptance pending.
