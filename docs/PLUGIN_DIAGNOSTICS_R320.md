# Plugin diagnostics — r320 development candidate

## Italiano
La raccolta diagnostica è disattivata per default. Il nucleo Rust espone
Session::start(false, root), che non accede al filesystem, e Session::start(true,
root), che apre una sessione esplicitamente autorizzata dal chiamante.
Il journal JSONL è separato dai dati di backup; registra anche status HTTP numerici e classi di dimensione in potenze di due quando disponibili. Swift include richieste HEAD/GET/PUT, lock e verifica integrità. Registra eventi tipizzati,
sequenza, tempo relativo e durata arrotondati a 100 ms, fase, esito e identificatore
del provider compilato quando noto. Il dispatcher generico registra i due ruoli
della coppia (eventi di inviluppo, non prova del punto esatto del guasto);
il probe dei moduli dinamici registra autorizzazione, avvio e timeout.
I messaggi di errore originali restano nel flusso ordinario, non nel journal.
Non vengono raccolti token, credenziali, argv, ambiente, stdout/stderr,
URL, nomi dei file, payload, stack dump o contenuti dei backup.

Su Unix il chiamante deve usare una directory assoluta, privata (0700),
di proprietà dell'utente di servizio, con tutti gli antenati protetti
e separata per principal. I journal sono creati in modalità 0600,
con ID casuale e sincronizzazione per evento. Limite 4096 eventi / 2 MiB.
Session::export o recover(root, id) genera in memoria un tar.gz con due
file a nomi fissi: manifest.json ed events.jsonl. Un evento iniziato ma
senza esito può indicare abort o interruzione, non prova un crash.
Il recupero scarta una riga finale incompleta, non accetta ID arbitrari,
campi sconosciuti o sequenze non valide. Nessun upload automatico.
L'archivio non è cifrato: il trasporto futuro deve essere autenticato e
cifrato, e il file conservato in uno spazio privato. Il download dalla GUI non è ancora disponibile. La CLI nativa ora offre una raccolta opt-in su tutti i comandi plugins. Windows rifiuta la persistenza finché
non sono qualificate le ACL native. Non usare questa API con percorsi
controllati dagli utenti, né esporla direttamente via HTTP.

## English
Opt-in structured journal; no capture or filesystem access by default.
The trusted caller owns the per-principal directory and authorizes capture,
recovery, listing, download and eventual purge independently of backup roles.
The generic pair dispatcher and signed-module health probe emit typed
events only. A scope is thread-local and must be explicitly propagated to
workers; a scope must not be held across asynchronous yields. No raw error,
command output, credential, endpoint, path or payload is serialized.
A durable journal on Unix supports manual recovery and a bounded tar.gz
export with fixed entry names. Unmatched events do not prove a crash.
Archive is not encrypted at this layer. Windows persistence is denied
until native ACL qualification. No public GUI/API download is implemented. The native CLI wraps plugin commands with an opt-in scoped session. Detailed per-adapter hooks remain incomplete.

## Native CLI (Unix, development candidate)

```sh
umask 077
mkdir -p "$HOME/.multi-backup-diagnostics"
chmod 700 "$HOME/.multi-backup-diagnostics"
multi-backup-native diagnostics run --directory "$HOME/.multi-backup-diagnostics" -- plugins COMMAND ...
multi-backup-native diagnostics export --directory "$HOME/.multi-backup-diagnostics" --session SESSION_ID --output "$HOME/.multi-backup-diagnostics/diagnostic.tar.gz"
```

The diagnostic ID is printed to stderr before execution; ordinary JSON stdout
and the plugin exit status are unchanged. Export can be requested after a
successful or failed command or after process restart. The destination must be
new and under a private directory. The diagnostic ID is not an authorization
token. The caller must enforce per-principal ownership. Raw archive is not
encrypted; do not share before reviewing and protecting it.

## Acceptance and outstanding integration
- Core tests: disabled no side effect, separate sessions, omitted raw error,
  unwind interruption, truncated tail recovery, non-private root refusal.
- Required before production: authenticated server/desktop settings and
  explicit per-job scope, all dedicated adapters and dynamic module ID/version,
  typed protocol status/error categories, transfer counters and retry/fencing
  events, isolated worker termination, process/node recovery, bounded retention,
  global disk quotas, audit, secure archive delivery and cleanup.
- Test authorization (owner, delegated role, admin isolation), malicious
  diagnostics, resource exhaustion, concurrency, abort/restart, Windows ACLs,
  Linux/macOS/Windows x86_64/arm64; no capture of credentials in injected faults.
- Add an optional diagnostic section per provider chapter in the six IT/EN
  production manuals, retain approved photographic covers and compact layouts,
  and regenerate source-bound PDFs after UI and workflow qualification.
- No READY promotion or production release on the basis of this change.

## r321 anonymization by design

No wall-clock timestamps, absolute paths, hostnames, IP addresses, account
names, emails, local session identifiers, raw configuration, error text,
credentials, or exact transfer sizes enter the exported schema-2 report.
Relative timings and durations use 100 ms resolution; byte counts are
bucketed down to powers of two at collection and export. Provider names
are public catalog IDs, never user-defined names. The local random directory
identifier is not serialized. Older schema-1 journals are not accepted by
the new exporter; use a fresh capture and never share raw historical logs.
Even minimized telemetry may be identifying in combination with other data;
no unconditional anonymity guarantee is made. GUI consent, retention,
encrypted delivery, Windows ACLs and cross-process event forwarding remain
pending.

## r322 — encrypted support export and worker crash classification

IT: per condividere un archivio diagnostico usare un recipient pubblico age
esplicitamente autorizzato; nessuna chiave privata deve essere inviata al
supporto. Il tar.gz minimizzato rimane in memoria e si pubblica solo il
ciphertext in una directory privata, senza sovrascrivere. Il journal locale
rimane privato e non cifrato a riposo; gestione retention/quote e GUI ancora
pendenti. Il broker Linux usa memfd sigillato (la politica swap e crash
collector dell'host va comunque gestita). WorkerCrash indica una terminazione
per segnale, non una diagnosi della causa. Nessun dump, segnale numerico,
stdout, stderr o input è inserito nel report. Le fasi interne del modulo
caricato richiedono ancora un canale diagnostico tipizzato tra processi.

EN: use the explicit approved public recipient for support export; never
send the recovery private identity. The minimized archive stays in memory;
only ciphertext is published to a new private destination. The local journal
is not encrypted at rest. Linux request input is a sealed memfd; host swap
and system crash collection require separate controls. WorkerCrash is a
signal termination classification, not a diagnosis of the cause. Detailed
child events, secure UI, quotas and retention remain pending.

```sh
multi-backup-native diagnostics export --directory PRIVATE_DIR --session SESSION_ID \\
  --output NEW_REPORT.tar.gz.age --recipient AGE_PUBLIC_KEY
```

## r324 — local retention and capture quota

Unix owner-private diagnostic roots now serialize creation, export and purge
with a root lock. Default retention 30 days, configurable per capture 1–365
via `--retention-days`. Maximum 64 sessions per root, at most 2 MiB / 4096
records each; capture fails closed when the quota is reached. Active journals
are locked and skipped. Cleanup uses journal mtime locally only, removes only
recognized expired sessions with exactly one validated ordinary journal, and
never recursively removes arbitrary directories or exported bundles. Explicit
`diagnostics purge-expired --directory PRIVATE_DIR --retention-days 30`
returns only the number removed. The root must be protected by the service;
server-wide aggregate quota, GUI authorization, retention of exports and
Windows ACL qualification remain open. No wall-clock timestamp is exported.

## r326 — typed worker telemetry candidate

Only an explicitly enabled Linux diagnostic session provisions an isolated
nonblocking Unix datagram channel. The worker host checks the descriptor and
sets close-on-exec before loading the signed provider. Each message contains
exactly eight bytes: allowlisted phase/outcome, bounded coarse duration, HTTP
status or none, power-of-two byte bucket, format marker. No text, credentials,
paths, receipts, stdout/stderr, environment or local identifiers. The broker
validates every packet, assigns the canonical provider, caps at 256 messages
per task, and persists only typed events tagged origin=worker. Malformed or
capped telemetry records a typed interruption; transport may drop packets
under pressure and a broker crash can lose uncollected packets. Relative
worker duration differs from parent collection offset. A signed native module
is trusted code, not a sandbox; malicious code could encode information even
through permitted numeric fields. GUI, Windows ACL, server jobs and full
worker sandbox qualification remain open. No automatic uploads.
