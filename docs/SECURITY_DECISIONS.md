# Security decisions for 0.1.0 / Decisioni di sicurezza per la 0.1.0

## r667 · [Gatekeeper](APPLE_SIGNING.md) · MB-15

r667 normalizes public Mac payload permissions, declares the app bundle type and checks fresh Gatekeeper verdicts and the read-only DMG before issuing a receipt.

La r667 separa i permessi dei file pubblici da quelli delle chiavi, dichiara il tipo di applicazione e controlla Gatekeeper e la copia montata dal DMG in sola lettura prima di produrre la ricevuta.

The signed archive, signing keychain and runner policy are separate trust boundaries. Correct the public modes before assessment. Reject payload links, extra signing sources, local overrides, conflicting verdicts and writable or altered images. Use the original keychain search list during assessment. Keep Gatekeeper enabled and never run an application from the signing job. Publish no tool text, path, key, fingerprint or account name in diagnostics.

La chiave privata rimane confinata. Il controllo esclude collegamenti nel pacchetto, firme locali, eccezioni di sistema, volumi scrivibili e modifiche ai file. L’unico collegamento previsto nel DMG è quello esterno all’app verso Applicazioni. Lo smontaggio è obbligatorio. Un errore interrompe il processo prima della ricevuta. I log della r663 non identificano la causa del rifiuto.

## r663 · Linux plugin tests / Prove dei plugin Linux

r663 isolates Linux worker tests from unrelated compiler and probe forks. A retained receipt pipe must fail for the expected reason. The next clean task and a quiescent uninstall must succeed on the first attempt.

La r663 isola le prove dei processi Linux dagli avvii del compilatore e delle altre sonde. Il test richiede il rifiuto specifico di un canale lasciato aperto, poi verifica una nuova operazione valida e la rimozione immediata del modulo senza tentativi aggiuntivi.

The failing receipt check is consistent with temporary file descriptor inheritance at fork, but the CI log cannot identify which process held the pipe. A test-only read/write lock keeps the other fixtures parallel while isolating the three Linux worker cases. The synthetic descendant still holds stdout after its leader exits. Require an open-channel error before the deadline, then repeat with a fresh worker. Keep the busy-lock denial. No broker code, production timeout, key, signing scope or trust policy changed. Never replay a real backup on an ambiguous receipt.

Il log non identifica il processo che ha mantenuto aperta la pipe. Un descrittore può restare aperto tra fork ed exec. Il blocco è limitato ai test. Un processo figlio che conserva davvero lo standard output deve essere respinto prima della scadenza. Resta obbligatorio il rifiuto della rimozione durante un blocco. Nessun cambiamento ai processi di produzione, alle chiavi o alle autorizzazioni. Non ripetere una scrittura reale in caso di esito incerto.

## r661 · [Apple Developer ID](./APPLE_SIGNING.md)

r661 checks the exact Developer ID Installer status, certificate chain and leaf fingerprint. A signing failure reports only the exception category and source locations. The first run explains how to sign with existing identities without reading secrets.

La r661 riconosce lo stato valido di Developer ID Installer e verifica la catena e l’impronta del certificato finale. Gli errori di firma indicano solo la categoria e le righe del codice. Il primo tentativo spiega come riutilizzare le identità senza leggere segreti.

Do not trust a status fragment or a fingerprint taken from another certificate. Keep the system verification, timestamped signing, expanded payload comparison, Apple acceptance and Gatekeeper checks. Diagnostic output excludes arguments, subprocess output, local variables and exception text. The initial instructions job has no environment or token permissions.

Rifiutare esiti parziali, certificati scaduti e impronte della CA al posto del certificato foglia. Mantenere i controlli di sistema, le firme con marca temporale, il confronto del contenuto e la verifica Apple e Gatekeeper. Nessun argomento, output dei programmi, variabile locale o testo di eccezione nei messaggi. Il job informativo non accede all’ambiente di firma.

## r660 · Developer ID

Protect two private keys, the notarization key, environment writer and signed outputs. A public push or an unrelated re-run must never obtain signing access. Require the maintainer, an exact branch restriction, a human environment review, a single operation bound to a run attempt and current source. Limit the temporary writer to this environment operation. No registration job consumes secrets. Treat project builds, ZIP entries and certificate inputs as untrusted. Do not execute a payload in the signing job. Require distinct certificate purposes, matching public keys and team, fresh Apple trust checks, exact CI artifact digests, approved filenames and notarization. Reject replay, substitutions and partial success. Stop for unexpected changes. Revoke the writer and affected Apple credentials and review the Actions audit trail before starting again.

Proteggere chiavi, credenziali e pacchetti. Il ramo e il revisore limitano l’accesso. Ogni richiesta riguarda una sola azione e un solo tentativo. I dati dei pacchetti non sono comandi. Rifiutare sorgenti diversi, impronte inattese, usi impropri dei certificati e mancata notarizzazione. Sospendere la firma e revocare le credenziali coinvolte in caso di incidente. Il gestore e il runner autorizzati rimangono nel perimetro di fiducia.

## r659 · [Windows signing / Firma Windows](SIGNPATH.md)

r659 corrects the r658 Windows lab metadata check. Accept only the exact Rust fields or Inno 6.7.1 space padding and require the four matching numeric product fields. The package under test stays at 0.1.0.658. No public signing or publication.

La prima prova Windows si è fermata prima della firma. Il nuovo controllo ammette solo i campi esatti o il riempimento di Inno e richiede anche la versione numerica completa. Versione del pacchetto invariata. Nessuna candidatura o pubblicazione.

## r658 · Windows trust boundaries / Confini della firma Windows

Protect signing authority, installer contents and network preferences. Reject unreviewed sources, substituted helpers, new paths, wrong leaf certificate and changed PE contents. Only dedicated submission jobs receive a scoped token. The owner approves each request and handles revocation. Test consent, origin and integrity before use. A matching inventory does not rule out a compromised compiler. Keep independent control over runner images, build inputs and trusted certificates.

Proteggere il token di invio, il contenuto degli installer e le preferenze di rete. Rifiutare sorgenti non approvati, file aggiuntivi, alterazioni, certificati diversi e firme di laboratorio in produzione. Sospendere la distribuzione se il compilatore o la catena di fiducia risultano compromessi. Consultare il [piano operativo](SIGNPATH.md) per revoca e verifica.

## Ownership and acceptance

The repository owner defines scope and accepts residual risk. Each maintainer owns implementation and must demonstrate the skills below on a disposable fixture before changing the corresponding boundary. The release operator verifies provenance, access controls and original receipts. A separate AI session checks each control using the assignments in [internal qualification](INTERNAL_QUALIFICATION.md). Withhold acceptance when evidence is unavailable. The project owner retains publication authority. No reviewer handles private signing material.

| Surface and owner | Requirement and assessed skill | Practical assessment and acceptance |
|---|---|---|
| Client and agent maintainer | Preserve both copies, pin paths and account identity. Understand Windows ACLs and POSIX aliases. | Run Windows–Unix reconciliation and the NTFS counter test. Deny a second name and an untrusted CA. A retry never reuses a committed sequence. |
| Server and cluster maintainer | Separate site grants, enforce CSRF and shared session revocation. Understand SQL transaction order and standby replay. | Replay a stale request against the second listener, interrupt replication, replace a standby. Deny stale writes and withhold the acknowledgement until the configured protection returns. |
| Module maintainer | Understand ABI length checks, supervised execution and key revocation. Pin the module before routing. | Run both Linux package targets. Reject a modified library and revoked signer before dispatch. Restore to a new destination and compare provider content. |
| Build and release maintainer | Resolve components, provenance and support status. Keep release trust separate from lab keys. | Reconcile the candidate inventory with installed bytes and verify current advisories. Withhold production for any missing target, untrusted signature or expired exception. |

Before an assignment or after changes to an identity, format or boundary, repeat the corresponding exercise and record role, revision, test identity, outcome and corrective action. Use the private owner register for operator-specific training and incident details. A passing build alone supplies no individual training record.

## Threats and incident response

Data flows from a tenant through the API and policy database to a signed worker, then through an encrypted archive to a new destination. Acknowledgements return through the shared catalogue. The installer and the offline identity have separate trust roots. High priority means the event could silently corrupt recovery or disclose another site's data. Medium means the event can expose limited metadata or interrupt service while data remains recoverable.

| Event and priority | Owner and control | Residual risk and review trigger |
|---|---|---|
| Partition between writer and quorum, high due to divergent writes | Cluster maintainer fences the minority, bounds offline activity to existing grants and reconciles event IDs. Check the partition suite and lease checkpoint. | Offline revocation can lag up to grant expiry. Recheck each voter, lease or transport change and after each partition. |
| Lagging replacement replica, high due to acknowledged loss | Database maintainer checks the epoch, standby replay and configured threshold. Stop the old primary and verify replacement seeds in the PG16 exercise. | A common failure domain can lose all replicas. Recheck before promotion and after changing quorum, storage or topology. |
| Substituted archive or destination, high due to silent data loss | Recovery maintainer pins size, digest, authenticated key and destination. Test a wrong key, malformed input, existing destination and independent readback. | A compromised origin can sign the wrong data. Recheck each format, signing authority and target change. Keep an independently retained recovery point. |
| Stolen session or provider token, high due to cross-site access | Identity maintainer revokes the grant, rotates the affected secret, invalidates sessions on all replicas and compares audit records. Test denied replay and wrong origin. | Cached credentials can survive outside the service. Recheck on incident and after any issuer, routing or credential-store change. |
| Actor information in logs, medium due to metadata disclosure | Service operator limits private audit access, rotates logs and checks public exports for tokens, actors and payloads. | Time and job identifiers can still correlate activity. Reassess upon a new export, retention policy or recipient. |

On incident, pause affected jobs and isolate the authority, preserve the original encrypted copies and private audit under a hold, then revoke access and rotate the affected keys. Recover to an empty destination with a separate operator. Compare the receipt, bytes and application data before resuming. Record the decision, failed controls and the next exercise. Keep potentially identifying evidence private.

| Information | Purpose, custody and disposal |
|---|---|
| Archive and owner metadata | The tenant controls selection and restore rights. Apply the repository retention policy after verified readback. A legal hold or WORM deadline blocks deletion. Correct catalogue metadata in a new revision and keep the original immutable. |
| Audit and session state | The service operator restricts audit files to the service account. Rotate while preserving ownership, inspect the new file and retain only for the documented site incident window. Revoke sessions immediately on logout. Remove expired rows through the admission transaction. |
| Lab data and reports | Each job uses generated values and keys, destroys its disposable storage on exit and uploads only the expected summaries. Native readback and review-index artifacts expire after 30 days. Recheck repository pins after expiry. |

## Support decisions

The unsigned development branch is the only supported test line for this cycle. Reproduce reports privately, assess exposure and freeze an affected release path as soon as a credible issue is identified. Review open alerts weekly and before every release. Retire a superseded trial when its replacement passes the full trial gate. Record the successor and migration notes before retirement. Retain the old recovery point until the new readback passes. The temporary Pillow decision in [the risk register](SECURITY_CREDENTIALS_AND_RISK.md) applies only to the development candidate. Its review is due on 30 December 2026 and it expires at 00:00 UTC on 6 January 2027. Any new finding, fix or changed exposure requires reassessment. No stable support term has been announced.

## Responsabilità e criteri di accettazione

Il titolare del repository stabilisce il perimetro, decide sul rischio residuo e autorizza la pubblicazione. Il responsabile di ciascun componente documenta competenze ed esercitazioni. L’operatore verifica provenienza, accessi e ricevute originali. I tre revisori IA esaminano i controlli assegnati su sessioni distinte da quella di sviluppo e sospendono il giudizio quando mancano prove.

| Responsabile | Competenze e prova richiesta |
|---|---|
| Client e agente | Gestione ACL Windows e alias POSIX. Provare riconciliazione, diniego di un secondo nome e di una CA estranea, interruzione NTFS e ripresa senza riuso del contatore. |
| Server e cluster | Transazioni SQL, replica e autorizzazioni per sito. Provare la revoca fra repliche, la perdita di una replica e la sostituzione. Richiedere il quorum prima di confermare. |
| Moduli | Limiti ABI, processi e revoca delle chiavi. Provare su entrambe le architetture il diniego prima del dispatch. Rileggere i dati ripristinati in una nuova destinazione. |
| Compilazione e distribuzione | Riconciliare componenti e file installati, verificare gli avvisi e le firme. Sospendere la produzione per piattaforme mancanti, firme non attendibili o eccezioni scadute. |

Ripetere la prova a ogni assegnazione e variazione del confine. Registrare ruolo, revisione, prova, esito e correzione. Conservare nominativi e formazione individuale nel registro privato del titolare.

## Registro dei rischi e risposta agli incidenti

| Minaccia e impatto | Responsabile, mitigazione e riesame |
|---|---|
| Partizione, priorità alta per divergenza delle scritture | Il responsabile del cluster esclude la minoranza e riconcilia gli eventi. Una revoca offline può attendere la scadenza della concessione. Ripetere dopo una partizione e a ogni variazione del quorum, della durata o del trasporto. |
| Replica obsoleta, alta per perdita di dati già confermati | Il responsabile del database verifica epoca, replay e soglia, ferma il vecchio primario e verifica le repliche sostitutive. Resta il guasto comune. Riesaminare prima della promozione e al cambio di topologia o storage. |
| Archivio o destinazione sostituiti, alta per corruzione silenziosa | Il responsabile del ripristino verifica dimensione, impronta, chiave e rilettura. Una sorgente compromessa può produrre dati errati validamente firmati. Conservare una copia separata e ripetere a ogni variazione di formato, firma o destinazione. |
| Credenziale sottratta, alta per accessi fra siti | Il responsabile delle identità revoca la concessione e le sessioni e ruota il segreto. Restano copie esterne. Verificare su incidente e a ogni cambio di emittente, instradamento o deposito. |
| Dati degli operatori nei log, media per esposizione di metadati | L’operatore limita gli accessi, ruota i log e controlla le esportazioni. Tempi e identificatori restano correlabili. Riesaminare al cambio di destinatari o conservazione. |

In caso di incidente sospendere le operazioni coinvolte, isolare l’autorità, preservare originali cifrati e log privati, revocare gli accessi e ruotare le chiavi. Ripristinare con un secondo operatore su destinazione vuota. Confrontare ricevute, byte e dati applicativi prima della ripresa.

Il titolare del deposito concede l’accesso e stabilisce la durata. Rettificare il catalogo con una nuova revisione. Rispettare i vincoli WORM e di conservazione prima di eliminare le copie. L’operatore riserva i log all’identità del servizio per la finestra locale degli incidenti, controlla il nuovo file dopo la rotazione e invalida le sessioni alla disconnessione. I laboratori usano dati sintetici e smaltiscono i temporanei a fine job. I rapporti nativi e l’indice delle revisioni scadono dopo 30 giorni.

La linea di prova è il ramo di sviluppo. Riesaminare gli avvisi ogni settimana e prima del rilascio. Bloccare subito i percorsi a rischio. Ritirare la prova sostituita dopo la verifica integrale della successiva e la registrazione delle istruzioni di migrazione. Conservare il punto di recupero finché la rilettura non riesce. Riesaminare MB-58 entro il 30 dicembre 2026. La deroga per la sola candidata di sviluppo scade il 6 gennaio 2027 alle 00:00 UTC. La versione stabile resta esclusa dalla deroga.
