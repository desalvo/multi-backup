# r571 — Private helper provenance under the versioned runtime root

## English

### Evidence from r570

Exact source `f07ae91b4293255171a14577bebbe93e055c341d`, Linux candidate run 50105536391 (AMD64 job 154488313433; ARM64 job 154488314359). Both runners verified the upstream Sigsum proof, built and installed the private DEB, and successfully completed an independent, real offline Rocky 10 RPM baseline (hybrid and classic helper restoration, wrong-key rejection, reinstall/removal, unchanged system age and age-keygen). Both strict Rust admissions correctly failed with the bounded category "unsafe path mode". The public path diagnostics showed mode 0777 for both /usr/share and /usr/share/doc on those runners, whereas the full versioned helper directory chain was root-owned 0755. Both scoped Go candidate cleanup steps succeeded. This is not a green Linux gate: the strict core restoration, signed-worker and full Rocky CLI qualification were not reached. Signed AFS run 50105536559 passed its existing offline contract; no live AFS cell evidence.

### Change and qualification

The single authoritative provenance receipt is now `/usr/lib/multi-backup/age/1.4.0/provenance.json`, beside the versioned bin directory. It is installed root-owned 0644; the full path is still checked for ownership, type and unsafe modes. No fallback to the old documentation receipt, no permissions changed on shared system directories. License and public upstream key documentation stay under the documentation directory. Candidate package versions advance to DEB `1.4.0~candidate2` and RPM `1.4.0-0.2.candidate`; these are unsigned development candidates only. No changes to upstream helper bytes, proof pins, trust policy, package signing, or default compatibility mode.

The Linux job checks the new receipt's exact bytes/mode, rejects a group-writable or missing receipt (with the helper binaries still installed), and reinstalls before subsequent checks. Existing negative and hybrid/classic recovery tests remain mandatory. The independent offline Rocky baseline is still required before full Rust CLI acceptance. Both candidates require exact-source requalification on native AMD64 and ARM64. The native installer wrapper now reruns when either the resolver or signed broker changes.

The real compiled AFS module gets a separate ephemeral test signature and exact local capability approval. The test exercises verified staged installation and ABI probe, exact signed manifest/signature/library preservation, a malformed pinned AFS operation rejected by the real worker, removal denied while approved, revocation and exact removal. The synthetic worker tests the explicit forwarding of the fixed private policy and environment isolation separately. Neither constitutes a real AFS backup or provider certification. No provider credentials, no live cell, no publication key.

Local validation: 13 Python regressions including actual fixture DEB build/extraction; shell syntax and YAML checked. Rust, Go, real RPM and live-cell qualification are not available in this local workspace. CI must provide real results. No production gate, READY promotion, compliance waiver, main merge, tag, upload or release. Historical Gitleaks, independent AgID/supply-chain review, external IdP/WARP and installer gates remain open until exact evidence exists.

## Italiano

### Evidenze da r570

Sorgente esatto `f07ae91b4293255171a14577bebbe93e055c341d`, run Linux 50105536391 (job AMD64 154488313433; ARM64 154488314359). Su entrambe le architetture: prova Sigsum verificata, DEB privato costruito e installato; RPM Rocky 10 offline realmente verificato con ripristino hybrid/classic, rifiuto chiave errata, reinstallazione/rimozione e binari di sistema invariati. Il resolver Rust ha correttamente negato l'ammissione per "unsafe path mode": le directory /usr/share e /usr/share/doc risultavano 0777; la catena privata versionata era root:root 0755. Cleanup Go riuscito in entrambi i job. Il gate Linux resta fallito: i test Rust completi, worker firmato e CLI completa Rocky non erano stati raggiunti. Run AFS firmato 50105536559 positivo per il contratto offline esistente, non per una cella reale.

### Modifica e qualificazione

L'unica ricevuta autorevole si trova ora in `/usr/lib/multi-backup/age/1.4.0/provenance.json`, root-owned 0644, accanto a bin. Tutti i controlli sulla catena di directory, tipo e permessi restano obbligatori: nessuna modifica ai permessi globali e nessun fallback alla vecchia ricevuta nella documentazione. Licenza e chiavi pubbliche restano nella directory documentale. DEB `1.4.0~candidate2`, RPM `1.4.0-0.2.candidate`: candidati di sviluppo non firmati, byte upstream e pin invariati.

La nuova CI prova anche ricevuta assente o scrivibile dal gruppo con helper ancora installati, preserva i controlli di manomissione e ripristino hybrid/classic e richiede il collaudo RPM indipendente prima della CLI completa Rocky. Il wrapper degli installer si riattiva anche per aggiornamenti di resolver e broker. Il vero modulo AFS compilato viene firmato con chiave temporanea di test e sottoposto a installazione verificata, probe ABI, conservazione della firma/capability, rifiuto di una richiesta incompleta, divieto di rimozione se approvato, revoca e rimozione. Il worker sintetico verifica separatamente il forwarding e l'isolamento dell'ambiente. Non è una qualificazione live AFS.

Verifiche locali: 13 test Python, anche DEB fixture realmente costruito ed estratto; sintassi shell e YAML. Rust, Go, RPM reale e cella AFS non disponibili localmente; risultati CI necessari. Nessuna promozione READY o produzione, deroga audit, merge main, tag o pubblicazione.
