# r560 — scoped evidence closure and disposable desktop API migration

## English

The r559 signed matrix (run 49921726740) succeeded in all 14 jobs, including macOS ARM64. The GCS role fixture was executed, not inferred. Reconciliation 49921726786 attempt 2 (job 153869577500) ended with `{"revalidated": 156}`, no unresolved scoped evidence. This does **not** make GCS field-qualified or promote the archived candidate roles to production readiness. It is not production authorization.

The r559 separate desktop experiment (49921726980) resolved eframe/egui 0.38.1 and wgpu 30.0.2 without the original paste/ttf-parser blockers and passed strict audit on Linux and Windows. It failed compilation in Linux application APIs and in the Windows DX12 dependency graph (gpu-allocator 0.28.0 using windows 0.58.0, unlike wgpu-hal 30.0.2 with windows 0.62.2). The committed baseline is still eframe 0.30; its findings remain open.

r560 keeps the real manifest and application source unchanged in Git. Its disposable probe applies a checked, single-file patch to the actual desktop source: root UI panels and style APIs, centered strokes, vault unlock branch, windows and repaint behavior, and updated WARP adapter/device setup. WARP and Glow are not disabled or replaced with synthetic tests. The original password/vault gate and native page order remain intact in the patch. The Windows graph experiment changes only the allocator's locked windows dependency edge from the observed 0.58.0 binding to the existing checksum-pinned 0.62.2 binding, then requires Cargo to independently reconcile it. Unexpected versions, duplicate edges, and non-registry destinations fail closed. No crate source, checksum, source registry, audit exemption, or production renderer feature is changed. The lock graph is inspected again; strict audit and compile use the resolved candidate, and the gate rejects remaining original blockers or a mismatched DX12 graph. Reports contain public package versions only, not lockfiles or binaries.

The test matrix now includes Ubuntu, Windows Server 2025 and macOS 15. Six Python regressions, workflow parsing, exact patch apply/reverse and source equality checks succeeded locally. Rust is not installed in the local environment; actual Cargo resolution, native compilation and audit require the hosted run. Native rendering, user interaction, installer qualification and production readiness require subsequent real tests: a compile success alone is not sufficient. No merge, tag, release, authoritative role promotion or security waiver.

API references for review:
- https://docs.rs/eframe/latest/eframe/trait.App.html
- https://docs.rs/egui/latest/egui/containers/panel/struct.Panel.html
- https://docs.rs/crate/gpu-allocator/0.28.0/source/Cargo.toml
- https://docs.rs/crate/wgpu-hal/30.0.2/source/Cargo.toml

## Italiano

La matrice firmata r559 (run 49921726740) ha completato 14/14 job, incluso macOS ARM64. I quattro ruoli GCS sono stati effettivamente esercitati nel fixture. La riconciliazione 49921726786, tentativo 2 (job 153869577500), ha restituito 156/156 evidenze rivalidate, zero mancanti. Questo non costituisce qualificazione GCS sul campo né promozione dei ruoli archiviati alla produzione.

L'esperimento desktop r559 (49921726980) ha rimosso paste/ttf-parser dal grafo candidato eframe/egui 0.38.1 con audit rigoroso positivo su Linux/Windows, ma non ha compilato: API applicative Linux e binding Windows divergenti per DX12. La baseline Git continua a utilizzare eframe 0.30; i relativi finding restano aperti.

r560 applica nel checkout temporaneo una patch controllata del solo sorgente GUI reale, adattando pannelli, stile, tratti, schermata di sblocco e WARP. Il gate del vault, l'ordine delle pagine e i renderer reali sono preservati. Si sperimenta l'allineamento esclusivo dell'arco windows di gpu-allocator al binding 0.62.2 già presente e verificato da checksum, lasciando a Cargo la verifica del grafo. Versioni inattese, archi duplicati o sorgenti non ufficiali vengono respinti. Nessuna modifica ai checksum, alle sorgenti delle crate, alle funzionalità dei renderer o alle eccezioni dell'audit. Il gate richiede l'assenza dei due finding originari e un grafo DX12 coerente. Non si pubblicano lockfile o binari.

La matrice include Ubuntu, Windows Server 2025 e macOS 15. Localmente: sei test Python, parsing YAML, applicazione/inversione patch e confronto sorgente positivi. Toolchain Rust assente in locale: risoluzione e compilazione reali, audit, rendering e pacchetti devono essere qualificati in CI e sul campo. Nessun merge, tag, release, promozione autoritativa o deroga di sicurezza.
