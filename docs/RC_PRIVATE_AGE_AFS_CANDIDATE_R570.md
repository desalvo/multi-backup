# r570 — signed private age AFS Agent candidate and diagnostic qualification

## EN

**Observed r569**: 43 of 47 workflows successful, production skipped,
weekly redacted secret scan failed, native installer aggregate failed after
macOS Intel cancellation (Python, ARM64 core, macOS ARM64, Ubuntu DEB and
Windows Inno succeeded). Both Linux age candidate jobs 154323071823 /
154323072415 successfully verified upstream Sigsum proof, created and
installed the DEB, verified binary hashes/version and unchanged distro age,
then failed in the new Rust resolver before vault creation. Both printed
PASS scoped Go candidate cleanup. No actual r569 Rocky RPM build reached.
The old generic InvalidData error was insufficient to localize the cause.
Do not declare the resolver fixed until real CI. The existing Gitleaks
historical owner-private review and independent release gates remain open.

**Resolver / package qualification.** Keep every r569 path trust, mode,
ownership, no-follow, size, digest and version guard. Return bounded,
non-secret reason categories separating path trust, receipt format,
schema, release, architecture, archive/proof pins, verifier policy, key pin,
helper bytes and version. Compare the receipt key digest to both the
embedded checked-in public key bytes and the independent pinned digest.
Add a builder-shaped receipt regression and run focused installed-helper
test before full archive/vault tests. Log only fixed public install path
metadata. Separate Rocky offline helper lifecycle from the Rust CLI test:
first build and run the real RPM using the same verified DEB extraction;
capture failure without loss of Ubuntu diagnostics, then require baseline
success and the full native CLI qualification. No bypass, no test skip,
no upload, no republishing. Actual RPM/CLI remains required.

**Signed candidate capability.** The only strict signed task admitted for
further authorization is the pinned Linux AFS B-In operation
`afs-agent-dump-v1` with exact expected module digest, explicitly
`MULTI_BACKUP_AGE_MODE=private-linux`. The raw Ed25519-signed manifest
must contain `"private_age":"private-age-afs-agent-1.4.0-v1"` for AFS
with B-In role, and local owner-only approval's roles/capability array must
also contain `private-age-afs-agent-1.4.0-v1` in addition to B-In.
Existing exact digest/version/signer/role authorization and revocation
remain mandatory; no manifest assertion alone grants authority.
Unknown/out-of-scope signed extensions are denied, legacy manifest
schema remains compatible, and lifecycle parses the same signed format.
The field is not yet exposed in public inventory or automated release
signing. It is a candidate assertion from a trusted signer/administrator,
not evidence of production qualification.

The broker rechecks local approval at launch, verifies installed private
helper before worker spawn, and retains env_clear with sanitized PATH.
Forward only constant nonsecret policy value private-linux. AFS's Agent
dump process resolves via shared verifier and then clears the helper
environment. Existing default absolute distro age behavior remains when
policy is unset. Nonpinned requests, other operations or roles/providers,
legacy or unsigned manifests, missing approval, wrong digest, revocation
and missing/unsafe helper fail closed; no fallback. Other AFS isolated
writes and the full provider fleet remain prohibited in strict mode.
Do not enable strict mode in production services.

New Rust acceptance: actual signed synthetic offline ABI worker exercises
signature/capability/approval/digest/revocation/operation and environment
isolation, not a live cell or production signature. Actual AFS crate
unit test checks helper selection while installed and absent. Existing
r569 full restore and negative tamper/missing tests stay mandatory.
Local Python package fixture + static contract checks and Bash/YAML only;
Rust compiler, Docker and RPM toolchain unavailable locally.
Full AFS native roundtrip, correct signed package provisioning,
GUI/server/agent endpoints and production package signing still required.

Dependencies of historical provider evidence changed. r569 exact source had
43 successful workflows but no new all-role promotion; reconcile affected
roles on the new exact source. AgID independent reviews, Gitleaks, external
IdP, WARP, production signing, macOS Intel and release gate remain open.

## IT

**Evidenza r569**: 43 workflow riusciti su 47; produzione saltata,
scansione segreti fallita, installer aggregato fallito per annullamento
macOS Intel. Le due CI Linux hanno realmente verificato Sigsum e il DEB
installato, inclusi hash/versione e age di sistema invariato, ma il
resolver Rust ha rifiutato la creazione del vault. Pulizia Go riuscita
in entrambe; il vero RPM non è stato raggiunto. Il motivo specifico
del rifiuto non è ancora dimostrato: nuove categorie di errore circoscritte
e test mirati, non si dichiara risolto prima delle CI reali.

**Nuova abilitazione candidata AFS**: solo Agent Linux, ruolo B-In,
operazione `afs-agent-dump-v1` con digest esatto e policy privata esplicita.
Richiesti sia la capability nel manifest Ed25519 firmato sia il consenso
locale per lo stesso digest/versione/firmatario/ruolo. Il valore
`private-age-afs-agent-1.4.0-v1` non è un nuovo ruolo operativo.
Il broker verifica anche l'helper e ricontrolla la policy; mantiene
l'ambiente isolato e passa esclusivamente la selezione non segreta
`private-linux`. Il modulo AFS usa il resolver comune; nessun downgrade
in modalità privata. Altri percorsi indipendenti, scritture AFS e servizi
di produzione restano non qualificati; modalità ordinaria invariata.
Non è una qualifica su cella AFS reale; il test firma ed esegue un modulo
sintetico offline per i confini del broker e il test del vero crate AFS
verifica il selettore. Nessun ampliamento dei ruoli READY.

**CI**: diagnosi sui percorsi fissi e ricevuta senza credenziali, pin chiave
incorporata e SHA-256 separato, prova Rust mirata prima del restore,
RPM reale offline indipendente dal resolver, seguito dal collaudo CLI
obbligatorio. L'errore della fase RPM non annulla le diagnosi Ubuntu
ma resta bloccante. Tutto candidato non firmato, senza upload o rilascio.
Test Rust/RPM effettivi ancora da confermare. Prossimi: collaudo reale
AFS con agent, firme helper/pacchetti e migrazione degli altri moduli,
qualificazione exact-source, macOS Intel e revisione indipendente
della sicurezza. Nessun merge/tag/release.
