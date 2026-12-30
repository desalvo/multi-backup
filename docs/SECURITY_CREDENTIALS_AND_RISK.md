# Credential security and vulnerability governance — r243 follow-up

Status: mandatory design and acceptance requirements. The weekly workflow is implemented; its CI and activation on main must be verified. This document does not assert that the existing vault or all provider adapters satisfy these requirements.

## Identity and authorization

- Personal provider credentials belong to the authenticated user, including an administrator acting personally. GitHub (including authorized organization/repository access), Dropbox, iCloud, Google Drive, OneDrive, ownCloud, Nextcloud, WebDAV, Alfresco and S3 use personal or explicitly delegated credentials. An administrative resource is not a shared personal credential.
- Deny by default. A backup/restore grant must bind tenant, subject, resource, provider, allowed operation, destination and validity; enforce it at API submission, execution, retry, restore and revocation. A backup grant does not imply restore, delete, export or credential retrieval.
- Administrative actions require separate role, least privilege and step-up MFA for high-risk actions. No admin UI, API or job log may display another user's secret. Recovery/break-glass access is separate, time-limited, audited and requires explicit approval.
- Account passwords are one-way Argon2id hashes with independent random salts and calibrated resource costs. Provider tokens, refresh tokens, SSH keys, API keys, database passwords, signing keys and age private identities require authenticated encryption, not password hashing. Use per-identity or per-credential data encryption keys; bind owner, tenant, provider and credential identifier as associated data. Wrap keys with a separately controlled KEK, preferably KMS/HSM/OS secure storage; version and rotate keys without exposing plaintext. Secure migration and backup of the vault must preserve isolation. Fail closed if unavailable.
- Use macOS Keychain, Windows protected credential storage, Linux Secret Service or an equivalent protected vault; secure server/agent transport with verified TLS and appropriate mutual authentication. No credentials in CLI arguments, URLs, environment dumps, shell traces, browser local storage, repository, release artefacts, crash dumps or telemetry. Limit process exposure and zeroize buffers where supported. Never rely on masking as the only defense.
- Jobs receive only scoped credentials needed for their lifetime; prefer short-lived OAuth or workload identity. Refresh, revoke and rotate without broadening access. Protect unattended operations through explicit scoped grants and key custody, not plaintext persistence.
- Recovery keys are independent of provider credentials. Export requires step-up authentication and explicit consent; preserve authenticated encryption and use restrictive file permissions. No implicit admin decrypt-all path. Explain the operational boundary: a fully compromised process or host with access to decrypted keys cannot be made harmless by encryption at rest alone.

## Weekly security monitoring

The workflow .github/workflows/weekly-security.yml runs Mondays at 03:37 UTC, on demand, and on relevant development-branch changes. Scheduled execution becomes active only after the workflow is on the default branch. The scanner runner has read-only repository access, no persisted checkout credentials, and no deployment/provider secrets. An isolated owner notification job has issues:write only on the trusted default branch. Public tracking issues contain only generic status and run link, not scanner findings or secret material. Review findings privately and reproduce as necessary.

Scans: Python runtime and documentation dependencies (pip-audit), static Python analysis (Bandit), Rust advisory database (cargo-audit), and redacted Git history secret scanning (Gitleaks). Missing committed Cargo lockfiles are explicitly a failed coverage check, even when a temporary resolution is audited. Nonzero scanner status, skipped steps or unavailable advisory services must not be interpreted as clean. Current scope does not certify containers, OS packages, Gradle/Swift, compiled binaries or complete code security; add their SBOM/advisory/SAST jobs before claiming complete coverage.

Use GitHub private security alerts/advisories when enabled; the owner reviews each finding and chooses remediation or documented acceptance. Update dependency/tool versions through reviewable PRs and require exact-source CI. Configure GitHub security and issue notifications for the owner; do not assume email delivery from a successful issue API call.

## Risk acceptance

A risk acceptance must identify the advisory, affected package/version and scope, severity and exploitability, rationale, compensating controls, named owner/approver, review date and expiry (maximum 30 days by default). Critical/actively exploited defects, exposed credentials, authentication/authorization bypass and loss of backup integrity require remediation or credential revocation; no routine release waiver. Public issues must not contain secrets or detailed vulnerabilities. Use a private security advisory or controlled risk register; GitHub alert dismissal requires an explicit reason and comment, not a bulk suppression. Reassess upon a new version, new evidence, expiry or change of severity.

Closing a tracking issue, dismissing an alert or accepting risk administratively does not automatically override an existing release gate. See the bounded RC decision below. Production requires remediation.

## Required verification before credential readiness

Test user A vs user B vs administrator, cross-tenant and ID substitution, tampering with owner/provider AAD, revoked/expired grants including queued jobs, rotation/restart/HA, vault unavailable, data migration, restore target authorization, key export, log/HTTP response/artefact leakage using synthetic canary secrets, MFA/re-authentication and audit immutability. Test backup/restore independently for every role and plugin. Do not mark new READY or merge a candidate merely because the weekly scan workflow exists. Physical hardware is optional for RC/production; real or emulated software acceptance and exact-source CI remain mandatory.

## Residual dependency review — r244

Latest combined Rust audit: 9 entries across 3 components (2 core, 3 server, 4 desktop); no exceptions or acceptance. Gitleaks and Python checks passed independently. The following reverse-dependency paths are derived from committed Cargo.lock files:

| Advisory | Scope | Dependency path / required action |
|---|---|---|
| RUSTSEC-2023-0071 | Server | openidconnect 4.1.0 -> rsa 0.9.10. Private-key timing side channel; the current relying-party login path uses IdP signature verification, but review reachable private-key operations and prove the boundary before claiming non-exploitability. No stable upstream fix verified; replace dependency or obtain explicit, narrowly reviewed owner decision if policy permits. |
| RUSTSEC-2025-0134 | Core, server, desktop | ureq 2.12 -> rustls-native-certs 0.7.3 -> rustls-pemfile 2.2.0; server also axum-server 0.7.3. PR #65 updates server listener to 0.8.0, which uses rustls-pki-types; separate client migration must preserve system trust roots, certificate validation, redirects, proxy policy and native packaging. |
| RUSTSEC-2026-0543 | Core, server, desktop | chrono 0.4.45 direct core/server and transitive OAuth/OIDC/serde_with. Plan migration to maintained jiff/time, with UTC timestamps, serialized manifests, retention and scheduler compatibility. Direct-only replacement will not eliminate all server paths. |
| RUSTSEC-2024-0436 | Desktop | metal 0.29.0 -> paste 1.0.15; update GUI/GPU stack with macOS and Windows WARP regression. |
| RUSTSEC-2026-0192 | Desktop | owned_ttf_parser 0.25.1 -> ttf-parser 0.25.1; follow upstream font stack migration and verify rendered GUI/font regressions. |

References: https://rustsec.org/advisories/RUSTSEC-2023-0071.html ; https://rustsec.org/advisories/RUSTSEC-2025-0134.html ; https://rustsec.org/advisories/RUSTSEC-2026-0543.html ; https://rustsec.org/advisories/RUSTSEC-2024-0436.html ; https://rustsec.org/advisories/RUSTSEC-2026-0192.html ; https://docs.rs/crate/axum-server/0.8.0/source/CHANGELOG.md .

Maintenance warnings are not equivalent to demonstrated exploitable vulnerabilities, but current release policy intentionally fails closed on both. This register is tracking only, never an exception list. No automatic waiver, broad rule suppression, dependency renaming to hide advisory, or disabled authentication feature is permitted. OIDC/SMTP owner-only file protection PR #63 passed dedicated tests and was integrated at 3578277c; the complete personal vault and delegated job security remain unqualified. The owner must explicitly approve any future risk exception separately from GitHub Actions run approvals.

## Independent installation and open-source trust contract

Multi Backup must remain independently installable, including in an isolated network with locally supplied packages and provider endpoints. The complete operational source, public interfaces, cryptographic algorithms, security enforcement and build instructions remain public. No developer-operated account, escrow, universal credential, proprietary private component, required telemetry or developer storage is part of the runtime trust boundary. Update checks may be explicitly enabled by operators; they cannot transmit backup credentials or require developer registration to perform backup/recovery. Each installation generates its own secrets, salts, identities and trust roots; do not share defaults across unrelated instances. Local administrators manage their own infrastructure, not users' personal provider secrets; project maintainers have no implicit access to deployments. Provider credentials and recovery material never leave their authorized scope.

Acceptance must include two independently provisioned installations, denial of cross-instance gateway/recovery credentials and grants, offline startup and local backup/restore without developer services, credential isolation and revoke/retry enforcement. PR #66 adds focused gateway/recovery isolation tests and a descriptor-verified projected secret reader; full server, Kubernetes/OKD and personal/delegated job qualification are still required. No claim that all requirements are implemented yet.

Private operator architecture and custody artifacts, even ciphertext, must not be tracked in the public repository. The public confidentiality guard checks reserved paths/names and runs in mandatory security scans; it is supplementary to history/secret scanning, not proof of no sensitive content. No private repository or private document is a build/runtime dependency.

## r580 · Local history coverage / Copertura della cronologia locale

Before the private owner review, refresh the intended branches and tags in a trusted full standalone clone. Check out the exact candidate. The owner command `bash scripts/security-review-local.sh` now runs a local Git preflight before creating a report or pulling the scanner. It refuses shallow, partial, linked or externally stored history, replacement refs, grafts and missing reachable objects. It cannot detect refs never fetched or guarantee the remote has not changed. The new helper only checks local Git metadata and reachable objects. The actual owner scan and review remain separate. Keep all findings, credentials and reports private. Never run the owner script in CI.

Prima della revisione riservata aggiornare i rami e i tag interessati in un clone completo, autonomo e fidato. Selezionare il commit da verificare. Il comando del proprietario `bash scripts/security-review-local.sh` verifica la cronologia locale prima di creare il rapporto o scaricare lo scanner. Rifiuta cloni superficiali o parziali, copie collegate, oggetti esterni, riferimenti sostitutivi, innesti e oggetti raggiungibili mancanti. Non può rilevare riferimenti mai scaricati o variazioni successive sul server. Il controllo preliminare non esegue la scansione. Conservare privatamente risultati, credenziali e rapporti. Non eseguire il comando del proprietario in CI.

## r581 · Documentation dependencies and writes / Dipendenze e scritture dei PDF

CI installs the documentation manifest for the publication tests and renderer. The supported PDF manipulation library is pypdf 7.4.2 or newer in the 7.x series. Both requirements files trigger the security workflow. All dependency advisories still block the scan. Use a private environment for review and keep diagnostic details out of source, issues and artifacts.

The cover generator works on build-owned PDFs in a trusted output directory. It now writes a unique, exclusively created sibling and closes it before atomic replacement. A failed write or replacement leaves the previous PDF intact. An unrelated file with the former staging name is preserved. This does not authorize imports of untrusted PDFs or writes into shared directories.

La CI installa le dipendenze di documentazione dallo stesso manifest per le prove e per la generazione dei PDF. Il generatore richiede pypdf dalla versione 7.4.2 della serie 7.x. Le modifiche a entrambi i manifest avviano la scansione di sicurezza. Ogni avviso sulle dipendenze resta bloccante. Esaminare i dettagli in ambiente privato senza inserirli nel codice, nelle segnalazioni o negli artefatti.

Il generatore di copertine opera su PDF prodotti dalla build in una cartella fidata. Crea un file temporaneo esclusivo nella stessa cartella e lo chiude prima della sostituzione atomica. Se la scrittura o la sostituzione fallisce, il PDF precedente resta intatto. Un eventuale file con il vecchio nome temporaneo rimane invariato. Restano esclusi PDF esterni e cartelle condivise.

### Comparing Python scans / Confronto delle scansioni Python

The weekly job checks every active direct requirement against the resolved version in its private report. A shared finding requires the same normalized package, resolved version and advisory ID in both reports. Counts distinguish repeated findings and missing fix metadata. A listed fix may still be unavailable or incompatible. Any unaccepted finding, missing requirement, skipped package, malformed report or inconsistent exit status blocks the check. Reports and logs remain private.

Il controllo settimanale verifica che ogni dipendenza diretta attiva compaia nel rapporto con una versione compatibile. Due riscontri coincidono solo se concordano pacchetto normalizzato, versione risolta e identificativo dell’avviso. I conteggi distinguono le ripetizioni e gli avvisi privi di una versione correttiva indicata. La disponibilità effettiva della correzione va verificata. Ogni avviso non accettato o scansione incompleta blocca il controllo. Rapporti e log restano riservati.

### MB-58 · Temporary RC decision / Decisione temporanea RC

On 23 December 2026 the repository owner approved one residual availability risk for the unsigned development candidate. Review by 30 December. Expiry is 6 January 2027 at 00 UTC. The owner retains the detailed record privately. Revoke on changed severity, exploitation evidence or new exposure. Upgrade both manifests when a corrected release is available and remove the exception after validation.

Only a push or manual run on the named r423 branch in the original repository may report acceptance. The weekly review and the candidate's full checks run both strict audits. Each must return the same single reviewed package, version, advisory and alias with no fix. The stable PyPI metadata must independently agree. Any additional alert, stale or incomplete evidence, direct reference to the affected API in scanned Python sources, or failed lookup blocks acceptance. The source check is lexical and cannot exclude indirect calls. Keep GUI and publication inputs under build control. A warning records the residual risk. All production paths remain strict.

Il 23 dicembre 2026 il proprietario ha accettato un singolo rischio residuo di disponibilità per la candidata di sviluppo. Riesame entro il 30 dicembre e scadenza il 6 gennaio 2027 alle 00 UTC. Il registro dettagliato resta privato. Revocare in caso di variazioni della gravità, sfruttamento o nuova esposizione. Aggiornare entrambi i manifest appena disponibile la correzione e rimuovere l’eccezione dopo la verifica.

Solo push o esecuzioni manuali sul ramo r423 originale possono beneficiare della decisione. Entrambi gli audit devono concordare su un unico avviso senza correzione, inclusi versione e alias. Un controllo separato su PyPI verifica la versione stabile e i dati dell’avviso. Dati mancanti, nuovi avvisi, errori di rete o riferimenti diretti all’API interessata nei sorgenti Python bloccano l’accettazione. La ricerca testuale non esclude chiamate indirette. Usare solo risorse controllate per GUI e pubblicazioni. La CI segnala il rischio residuo e mantiene tutti i vincoli di produzione.

#### 2026-12-30 · Early RC2

The owner extended MB-58 to the signed Early RC2 release and expressly requested Pillow in application packages. The only approved exception covers Pillow 13.0.0, CVE-2026-137940, GHSA-rr9w-vmjp-9cg9. Store a hash-pinned offline wheel and notice. No runtime import, automatic installation or untrusted image processing. Repeat both audits before signing. Stop on any changed finding, patch, expiry or new exposure. The unchanged cutoff is 2027-01-06 00 UTC. No stable authorization.

Il proprietario ha esteso MB-58 alla RC2 Early firmata, chiedendo di includere Pillow nei pacchetti applicativi. Allegare la wheel verificata e l’avviso senza attivazione automatica. Ripetere i due audit prima della firma. Bloccare al primo cambiamento del rischio, alla disponibilità della correzione o alle 00 UTC del 6 gennaio 2027. La stabile resta bloccata.

Protect the release boundary against artifact substitution, stale runs, privilege escalation and replay. Reconcile the branch and both independent lab workflows before moving bytes into the signing job. Use separate GPG and Ed25519 pins. Keep publishing credentials out of build and signing, and signing keys out of deployment. Verify exact asset and OCI identities. Publication across registries is sequential and partial failure needs reconciliation. Details in [Early RC2](EARLY_RC2.md).

#### 2026-12-31 · Early RC3

The owner renewed the same MB-58 exception solely for [RC3 Early](EARLY_RC3.md). Retain the exact 13.0.0 offline wheel, advisory, hash checks and dual audit. Stop on a patch, changed exposure, new finding or 2027-01-06 00 UTC, whichever comes first. The disposable Authenticode certificate is approved solely for the laboratory. Verify the signed fingerprint and the negative tamper test. Do not install a trust root on clients.

Il titolare ha esteso MB-58 alla sola RC3 Early alle stesse condizioni della RC2. Conservare la wheel 13.0.0 inattiva, il doppio audit e il blocco della stabile. Interrompere alla prima correzione, variazione del rischio, nuovo avviso o alle 00 UTC del 6 gennaio 2027. La firma Windows autorizzata vale per il laboratorio. Verificare l’impronta e il rifiuto della copia manomessa senza estendere la fiducia sui dispositivi degli utenti.
