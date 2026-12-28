# r635 · Deterministic OIDC regression / Regressione OIDC deterministica

[Source / Sorgente](https://github.com/desalvo/multi-backup/commit/b6af43a69599017fbadae1f87c303b3f3c5b822c) · [Server job](https://github.com/desalvo/multi-backup/actions/runs/52269583153/job/161678424451) · [Integrated attempt / Tentativo integrato](https://github.com/desalvo/multi-backup/actions/runs/52269583412/attempts/1) · [Installers / Programmi di installazione](https://github.com/desalvo/multi-backup/actions/runs/52269582946/attempts/2) · [Review index / Indice delle revisioni](https://github.com/desalvo/multi-backup/actions/runs/52269582952)

## English

r635 stabilizes the OIDC regression fixture across second boundaries. Authentication and package behavior are unchanged. Recheck all decisions on the current source.

The negative test verifies that changed claims cannot be used with the original signature. It originally sampled the clock twice. When the second read crossed a second boundary, subtracting one second could reproduce the original issue time and leave the test token intact. Change the original fixture value by one, assert that the serialized input differs, and keep the original rejection assertion. The change is limited to the Rust test module. OIDC validation, key selection and time tolerances remain unchanged.

r634 passed all seven independent installer jobs on retry and the Windows–Unix trial. The first integrated attempt lost two hosted Mac jobs. Both Linux matrices agreed on all 180 module hashes. Reconcile subsequent attempts separately. No production authorization.

For r634 attempt 1, the signed package receipts covered 180 recoveries, 568 role checks and 1,704 denials before worker entry. All 21 scoped recovery modules matched the matrix. Windows and PostgreSQL 16 passed 34 cases with 21 comparisons. The Windows ZIP, installed copy and all four helper files were checked independently. The six available package hashes include the Apple ARM DMG. The Intel installer and the ARM module contract received no runner. Keep trial attempts separate.

The OCI inventory now accounts for 93/93 notices. The two LXC archives were remeasured at 157/157 and 149/149. All 555 Rust archives and 16 Linux wheels have declarations. Of 58 nonstandard notice cases, 56 upstream manifests matched their recorded revisions. The two GNU winapi crates carry headers without revision data. r-efi includes MIT text in AUTHORS. Review dispatch attribution and the Apple SDK references of objc2. Three font assets were identified byte-for-byte in both Linux and Windows GUI payloads. Review the Hack, Ubuntu and egui icon notices and their packaging. A clean Windows environment, effective linked and loaded components, redistribution clearance, authenticated provenance and authorized release signatures remain separate concerns. Test keys have no distribution authority.

## Italiano

La r635 corregge un dato di prova OIDC dipendente dall’orologio. Restano invariati autenticazione e pacchetti. La r634 ha superato la verifica separata dei programmi di installazione, il collaudo Windows–Unix e il confronto di 180 impronte dei moduli. Tenere separati i tentativi integrati e controllare i nuovi pareri.

La prova negativa deve respingere un messaggio modificato con la firma originale. Prima leggeva due volte l’orologio. Al cambio di secondo la sottrazione di un secondo poteva riprodurre lo stesso istante e lasciare intatto il messaggio. Ora la prova modifica direttamente il valore originale e controlla che i dati serializzati siano diversi prima di verificare il rifiuto. Sono invariati i controlli OIDC, la scelta delle chiavi e le tolleranze temporali.

Nel primo tentativo r634 sono riusciti 180 recuperi dei pacchetti firmati, 568 controlli dei ruoli e 1.704 dinieghi prima dell’avvio del processo. I 21 moduli di recupero corrispondono alla matrice. Windows e PostgreSQL 16 hanno superato 34 casi con 21 confronti. Sono stati ricontrollati la copia portabile, l’installazione Windows e i quattro programmi ausiliari. Le sei impronte disponibili includono il DMG ARM. GitHub non ha assegnato un runner per il DMG Intel e per la verifica dei moduli ARM.

L’inventario OCI copre le note di 93 pacchetti su 93. La rilettura degli archivi LXC ne conferma 157 su 157 e 149 su 149. Tutti i 555 archivi Rust e le 16 wheel Linux dichiarano una licenza. Su 58 casi con note atipiche, 56 manifesti coincidono con la revisione di origine. I due winapi GNU hanno intestazioni senza revisione. r-efi include il testo MIT in AUTHORS. Verificare l’attribuzione di dispatch e i richiami agli SDK Apple di objc2. I file dei caratteri Hack, Ubuntu e icone egui sono presenti byte per byte nelle interfacce Windows e Linux. Verificare le note incluse nella distribuzione. Restano da riconciliare il funzionamento su Windows pulito, i componenti collegati e caricati, le condizioni di ridistribuzione, la provenienza e le firme autorizzate.

## Reproduction / Riproduzione

```sh
cargo test --locked --manifest-path rust-server/Cargo.toml --bin multi-backup-server oidc::tests::actual_ec_signature_and_negative_claims -- --exact
cargo test --locked --manifest-path rust-server/Cargo.toml
python3 scripts/ci/check-agid-security.py
```
