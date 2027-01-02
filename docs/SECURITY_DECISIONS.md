# Security decisions for 0.1.0 / Decisioni di sicurezza per la 0.1.0

## r671 · MB-18 · [Google Play](https://github.com/desalvo/multi-backup/blob/ci/google-play/docs/GOOGLE_PLAY.md) · 2027-01-02

r671 prepares the Android 16 Play bundle for the HTTPS console. The separate preview and both Apple distribution routes remain independent.

La r671 prepara la console HTTPS per Android 16. Il pacchetto Play è separato dall’anteprima e dalle due procedure Apple.

r670 console, Xcode and documentation passed. Candidate tests passed locally. Verify the Play workflow on this commit. No Play submission or production approval.

The app ID, version, bundle and future upload identity cross the build and signer boundary. Use hosted ephemeral runners, pinned actions and bundletool digest, no publishing credentials, an unsigned retained bundle, an isolated emulator, and checks on the actual manifest and DEX. A verified source and trusted CI log digest must be checked before using the separate offline key. Recheck third-party dependencies and server authorization before any distribution.

Il controllo separa l’artefatto della CI dalla chiave privata. Verificare identità, versione, firma e provenienza per prevenire sostituzioni. La prova riguarda il primo avvio su emulatore. Non qualifica le operazioni di backup o i provider.

## r670 · MB-17 · [Simulator checks / Prove sui simulatori](https://github.com/desalvo/multi-backup/actions/runs/53290924652/job/165040077078)

r670 isolates iPhone and iPad welcome captures on separate runners. Both check the same source and producer SHA-256 before simulator installation. The app code and the TestFlight workflow are unchanged.

La r670 separa le prove iPhone e iPad su runner distinti. Entrambi controllano il sorgente e l’impronta SHA-256 del pacchetto prodotto dalla CI prima dell’installazione. Codice delle app e procedura TestFlight invariati.

Run the two device checks independently on clean runners without signing credentials. Validate the downloaded simulator ZIP against the producer job output and exact source before extraction. Reject traversal, links, unexpected nesting, excessive size or the wrong platform. Copy only regular files to a private workspace. Sign the simulator copy ad hoc. Bound installation to seven minutes, retain separate captures and fail the workflow on either device failure.

Il runner riceve solo il pacchetto non firmato della stessa esecuzione. Verifica l’impronta comunicata dal job di compilazione prima di estrarre i file. Rifiuta collegamenti, percorsi esterni, piattaforme errate e dimensioni eccessive. La firma locale della copia per il simulatore non richiede chiavi Apple. Controllare le schermate separatamente e non trattare un timeout come una prova riuscita.

## r669 · MB-17 · [Console / TestFlight](https://github.com/desalvo/multi-backup/actions/runs/53283887625/job/165028651919)

r669 adds an offline welcome screen for iPhone, iPad and Android with original server artwork, a language selector, a connection guide and local version details. Both Apple console archives must declare exempt encryption as a Boolean.

La r669 introduce su iPhone, iPad e Android una pagina iniziale con immagine originale, selettore della lingua, guida alla connessione e versione disponibili offline. Verifica la dichiarazione di crittografia esente nei due archivi della console Apple.

The native setup screen can receive a pasted URL containing credentials. Keep drafts in memory, reject credentials and non-HTTPS origins in the existing native validators and keep the guide and information local. Never store rejected input or load an external image. Only the approved origin and the welcome language are needed for setup. The console uses system WebKit HTTPS. The server handles backup keys and encryption. Reassess both Apple declarations before adding cryptographic code or dependencies. Reject missing, numeric, text, true or contradictory metadata in the extracted apps. Temporary simulator captures use fresh devices with no account, credentials or production sessions. The ad hoc signature applies to a private simulator copy only.

La schermata accetta testo incollato che può contenere credenziali. Il controllo HTTPS precede il salvataggio e l’apertura della console. La guida e la grafica restano locali. La lingua riguarda solo la schermata iniziale. La dichiarazione si limita alle console Apple per Mac, iPhone e iPad. Riesaminarla quando cambiano le librerie o la cifratura del client. Usare dispositivi virtuali vuoti per le schermate. Sul runner Linux ospitato l’eventuale accesso a KVM è circoscritto all’utente della prova e la lista dei permessi viene ripristinata all’uscita. Nessuna credenziale TestFlight nei job della console.

## r668 · MB-17 · [TestFlight Mac](https://github.com/desalvo/multi-backup/actions/runs/53236613854/job/164934441323)

r668 restores the Mac app permissions during private TestFlight extraction and verifies both extracted archives on the Mac runner. The recovery commit permits only a single macOS export.

La r668 ripristina i permessi del pacchetto Mac durante l’estrazione privata e verifica entrambi gli archivi estratti sul runner Mac. Il commit di recupero permette un solo invio per macOS per tentativo.

The downloaded ZIP crosses a trust boundary before cloud signing. Recheck source, digest, one-use request, permissions, native slices, code signature and sandbox entitlements. Restore 0755 for the Mac directories and main executable and 0644 for regular resources inside a private extraction root. Reject links and unexpected executable files. Only the Mac export child uses umask 022 with a private temporary directory. Xcode output is reduced to fixed categories and bounded ITMS codes. Do not retain diagnostic files, credentials or command arguments in Actions logs. The owner still approves each protected deployment.

Un archivio alterato o una richiesta combinata potrebbero esporre le credenziali o ripetere l’invio iOS. Controllare identità e impronta prima dell’estrazione e ricontrollare la firma dopo la modifica dei permessi. Rifiutare i collegamenti e gli eseguibili imprevisti. La chiave resta privata e viene rimossa anche se Xcode fallisce. In caso di timeout consultare prima lo stato in App Store Connect. Non ritentare automaticamente.

## r666 · MB-17 · [Xcode 27](https://github.com/desalvo/multi-backup/actions/runs/53235140927/job/164857266245)

r666 requests XML from codesign when inspecting the Mac console. The signed entitlements must enable only the sandbox and outbound client access.

La r666 richiede a codesign i permessi della console Mac in formato XML. La firma deve consentire solo la sandbox e le connessioni in uscita.

The [Apple distribution procedure](https://developer.apple.com/documentation/xcode/creating-distribution-signed-code-for-the-mac) specifies XML for entitlement inspection. The console rejects tool errors, malformed and non-XML output, missing or additional keys and incorrect types before export. No new privileges or environment access.

I controlli escludono errori dello strumento, formati diversi da XML, permessi mancanti o in eccesso e valori numerici al posto dei booleani. Nessun nuovo privilegio o accesso alle credenziali.

## r665 · MB-17 · [Xcode 27](https://github.com/desalvo/multi-backup/actions/runs/53233378083/job/164851518414)

r665 verifies executable architectures when creating the console archives and again before TestFlight export. Require exactly arm64 on iOS and both arm64 and x86_64 on Mac.

La r665 controlla le architetture degli eseguibili sia alla creazione degli archivi sia prima dell’invio a TestFlight. Sono obbligatori arm64 per iPhone e iPad ed entrambe le architetture arm64 e x86_64 per Mac.

Reject missing, repeated or extra slices and fail closed on inspection errors. Pass the binary as one argument to the system tool. Exclude credentials from the inspection environment. The build remains unprivileged and Apple export requires owner review.

Rifiutare architetture mancanti, ripetute o inattese e interrompere la procedura se il controllo fallisce. Il processo di verifica riceve solo le variabili operative necessarie. L’invio interno richiede l’approvazione del titolare.

## MB-17 · [Console IT](MOBILE_CLIENTS_R218_IT.md) · [EN](MOBILE_CLIENTS_R218_EN.md)

r664 adds a separate installable Android preview and owner-approved internal TestFlight export for the iOS and Mac console on ci/xcode-27. The developer signing workflow remains isolated.

La r664 prepara l’APK di prova separato e gli archivi per iPhone, iPad e Mac. Solo il titolare può approvare un invio interno su TestFlight dopo la verifica della CI della console. Nessuna pubblicazione pubblica o modifica all’ambiente Developer ID.

The server origin, session cookies, build archives and Apple team key cross separate trust boundaries. Test wrong refs, owner identity, replay, artifact replacement, traversal, missing sandbox or device families and failed export cleanup. No key reaches the client builder, debug tools, job artifacts or signing subprocess environment. A team key can access other apps within its assigned role. Protect the exact source before approval and revoke compromised keys. Internal-only export and temporary Android signing do not imply public trust.

Le sessioni, gli archivi e la chiave del team richiedono protezioni distinte. Verificare sempre origine, autorizzazioni, impronta e numero di build. Il cambio server richiede uscita esplicita per revocare la sessione. I controlli locali non provano il comportamento sui dispositivi né l’esito di Apple. Un invio parziale va verificato prima di riprovare la singola piattaforma.

The Android interceptor checks origins independently of the navigation callback, including form submissions. Keep server CSP for redirects. Recheck the archive and run after approval. Verify minimal subprocess environments with synthetic credentials. Retain the earlier withheld decisions for the original proposal.

## MB-16 · Xcode 27 · 2027-01-02

r662 selects Xcode 27 on Apple Silicon with separate native Intel tests. Verify the SDK and the device, simulator and universal Mac console archives alongside the existing desktop and agent jobs. No upload to Apple or new signing environment in this checkpoint.

La r662 verifica Xcode 27 e gli SDK su Apple Silicon mantenendo i test Intel. La CI include gli archivi della console per iPhone, iPad e Mac e le prove native del desktop e dell’agente. La console usa il server HTTPS. La firma TestFlight e gli APK di prova restano separati.

The console accepts only an HTTPS server origin. An untrusted server or redirect may target the session or credentials. Keep verified TLS, remote server authorization and CSP, disallow embedded credentials and use a temporary website data store. The Mac app is limited to sandboxed outbound access. Protect the versioned SDK, target IDs and build outputs from substitution. Check the actual SDK, bundle, executable slices, sandbox entitlements and privacy manifest. Use an ad hoc Mac signature only to test entitlements. Archives confer no distribution trust.

La prova copre solo i client Apple. Le verifiche sui dispositivi fisici e il consenso alla distribuzione restano separati. Le prime revisioni A, B, C e D conservano anche i rilievi sulla proposta più ampia. B-02 e B-03 riguardano il filtro POST Android e l’ambiente dei processi di firma. La proposta separata ha un filtro sulle richieste Android. In questo ramo i controlli codesign hanno un ambiente minimo e la CI degli archivi non accede alle chiavi.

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
