# r550 — residual security and source evidence reconciliation

## English

r549 (ce901747da5aa7e0812a08c3ade17621adb0f4d4) completed 33 successful workflows, one failed security scan, and one intentionally skipped Production CI. The Rust focused and signed candidate package workflows passed. Security run 49839105955, job 153567517406, confirms zero core Rust findings, no serde/lettre vulnerabilities, and removal of the earlier serde/ECDSA yanked entries. Residual findings: server chrono 0.4.45 (RUSTSEC-2026-0543), RSA 0.9.10 (RUSTSEC-2023-0071); desktop paste 1.0.15 (RUSTSEC-2024-0436), ttf-parser 0.25.1 (RUSTSEC-2026-0192), yanked owned_ttf_parser 0.25.1. pip-audit still reported zero Python dependency advisories. Bandit/static and history-secret scans remained failing.

r550 replaces the yanked owned_ttf_parser lock record with registry-verified, non-yanked 0.25.3 (same ttf-parser dependency constraint). Locked resolution and actual audit must confirm. It does not fix the upstream ttf-parser unmaintained warning. Chrono has no patched version, RSA needs >=0.10 (openidconnect 4.1.0 requires ^0.9.2); paste and ttf-parser require maintained renderer/font dependency graph alternatives. No custom cryptography, blind major upgrade, or audit exceptions. Windows DX12/WARP native GUI acceptance must be preserved.

The mandatory scan now captures Bandit JSON privately, validates scan coverage, scanner status and allowed BNNN rule/severity fields, and emits only aggregate counts, never paths/code/messages. Empty, malformed, incomplete or inconsistent scans fail. No weakening of medium/high policy; findings still fail. Tests cover privacy and fail-closed paths.

The existing expansion source reconciliation is requested against r549 and r547 plus previously specified SHAs; the workflow uses exact required blob identities, completed successful runs/jobs, verified markers and strict candidate validation. No authoritative inventory changes or production promotion. The 33 green workflows are evidence inputs, not 33 qualified providers. Independent review of 18 AgID controls and Gitleaks findings remains necessary; run the owner-only helper on a trusted workstation.

## Italiano

La r549 ha concluso 33 workflow riusciti, uno di sicurezza fallito e una Production CI intenzionalmente saltata. Il nuovo audit conferma core Rust senza segnalazioni e rimozione degli otto advisory serde_json/lettre e delle versioni ritirate Serde/ECDSA. Restano cinque segnalazioni tra server e desktop, oltre a Bandit e Gitleaks. Aggiornato owned_ttf_parser alla 0.25.3 non ritirata, con checksum da registro e stesso vincolo su ttf-parser. La verifica Cargo/audit resta necessaria; ttf-parser non mantenuto rimane. Chrono non ha versione corretta; RSA richiede 0.10 ma OpenID Connect 4.1.0 vincola 0.9.2; paste/font parser richiedono migrazione delle dipendenze, preservando il renderer Windows DX12/WARP. Nessuna deroga.

Bandit ora produce un riepilogo di soli ID regola e conteggi per severità, verificando copertura, formato e codice di uscita. Nessun percorso, sorgente o messaggio viene pubblicato; rapporto incompleto o finding resta bloccante. Test negativi aggiunti.

Richiesta la riconciliazione delle evidenze dei provider utilizzando i run r549/r547 e gli SHA già indicati, con controllo dei blob e dei marker effettivi. Nessun aggiornamento dello stato approvato. Le 33 CI verdi non equivalgono a 33 provider qualificati. Restano revisione indipendente AgID e verifica locale dei risultati Gitleaks. Nessuna promozione RC.
