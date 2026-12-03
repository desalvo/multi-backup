# Azure Blob Storage — expansion chapter (lab verified)

IT: Profilo privato con provider `azure-blob`, account, bucket/container e credential_file assoluto (SAS HTTPS-only senza delete). B-In e R-In fissano ETag forte, byte e SHA; B-Out autentica age e usa PUT If-None-Match: * verso archive/*.age; R-Out scrive un nuovo restored/* con verifica indipendente. Limiti 8 MiB plaintext / 16 MiB ciphertext. Retention tramite policy del provider, nessuna cancellazione automatica; conservare ETag e ricevute. Azurite TLS e SDK Azure indipendente: CI 47120581939 PASS. Cloud reale, WORM, version history, delega/GUI e firma da qualificare.

EN: Private HTTPS-only scoped SAS with no delete, pinned account/container, ETag and independent SHA/bytes. Conditional create-only archive and restored namespaces; authenticate age, read back independently. 8/16 MiB bound. Azurite + independent SDK passed; real cloud, immutable policies, metadata/version history, signed lifecycle and GUI not qualified.
