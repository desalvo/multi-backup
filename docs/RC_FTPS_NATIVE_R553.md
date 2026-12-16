# r553 — native FTPS STOU transport

## English

r552 Rust focused 49846309772, signed lifecycle 49846309764, docs 49846309941, genuine libvirt 49846309860, virtual storage 49846309809 and trigger policy 49846309852 passed. Security 49846309787 confirmed removal of B103/B314, leaving B402 only; Rust core 0, server 2, desktop 2 and Gitleaks still fail.

Replace the Python ftplib STOU helper with an independent narrow Rust/rustls explicit TLS transport inside the signed FTPS module. It uses a fixed system trust bundle, normal hostname/IP verification and TLS 1.2/1.3, AUTH TLS before credentials, PBSZ/PROT P, exact CWD/PWD, bounded ASCII reply parsing, EPSV or strictly scoped IPv4 PASV (ignore supplied IP), only STOU for creation and RETR for fresh independent verification. Existing limits, exact confirmation, pin, rate control and name scope remain. No STOR, overwrite, deletion, fallback, proxy, or blind retry. Uncertain failures require reconciliation. New direct dependencies are already pinned in the workspace. Genuine signed FTPS CI includes plain-server output denial and existing all-four-role concurrent unique creation tests. Unit tests cover parser bounds and command/name denials. Actual build, TLS interoperability and security scan still pending; no claim of B402 elimination until scan. Remaining Rust and Gitleaks/AgID/evidence blockers remain. No RC.

## Italiano

La r552 ha superato Rust, matrice firmata, documentazione, libvirt reale, virtual storage e trigger policy. Audit 49846309787 conferma B103/B314 risolti; resta B402, oltre a due segnalazioni Rust server, due desktop e Gitleaks.

Sostituito helper Python ftplib STOU con trasporto Rust/rustls nel modulo firmato FTPS. Trust store fisso di sistema, verifica hostname/IP, TLS 1.2/1.3, AUTH TLS prima delle credenziali, PBSZ/PROT P, CWD/PWD esatti, parser risposte limitato, EPSV o PASV IPv4 con indirizzo del peer di controllo, solo STOU per creazione e RETR per rilettura indipendente. Limiti, conferma, digest e vincoli nome invariati. Nessun fallback in chiaro, STOR, sovrascrittura, cancellazione o retry cieco. Esiti incerti da riconciliare. Test unitari e prova reale aggiuntiva di rifiuto della scrittura su server in chiaro. Compilazione, interoperabilità TLS e audit da confermare. Nessuna RC.
