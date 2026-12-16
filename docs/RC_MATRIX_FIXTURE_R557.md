# r557 — restore documentation gate and retry missing native platform

## English

r556 reconciliation 49856721179/job 153630323576: 8 regression tests passed; 46/156 roles revalidated, 110 unresolved (90 preview/matrix, 20 native/server). Earlier 24/156 was the prior exact-source snapshot. All five r554 native labs finished successfully: Azurite 49854498034, snapshot ZFS/Btrfs 49854498232, genuine Ceph RGW/RADOS 49854498353, removable 49854498006, Hyper-V 49854498503. Signed lifecycle 49853878878 passed. r553 security 49853880006 confirmed Bandit zero medium/high and pip-audit zero, core Rust zero, server two, desktop two, Gitleaks still requires private review. No independent AgID reviews completed.

r556 documentation run 49856721335 failed exclusively in the historical FTPS fixture (test_network_primary_fixture_is_required_and_sufficient) because the retired Python helper is no longer accepted by the strict current validator. The test now explicitly rejects that historical record, and builds a separately labelled structural test fixture with current native blob hashes. It tests positive structural validation and denial of missing native/adapter/service/workflow pins, stale native hash, old helper and missing per-role marker. Historical archive, authoritative inventory and production validator remain unchanged. Unit-test records are not operational evidence. Reconciliation requested again on exact SHAs.

The r553 dynamic matrix 49853879705 had 13 successful jobs and one cancelled macOS ARM64 job 153620257866. GitHub accepted a targeted retry of that cancelled job. No claim that retry succeeded or that its attempt can supply prior-attempt jobs: the evidence checker continues to require matching run/job attempt, so a complete exact-source attempt may still be necessary. No product or lockfile change, no gate waiver, no release.

## Italiano

Riconciliazione r556: 46/156 ruoli rivalidati, 110 irrisolti (90 preview/matrice e 20 nativo/server); otto test riusciti. Tutti i cinque laboratori r554 e il ciclo di vita dei pacchetti firmati r553 sono verdi. Audit r553: Bandit zero, pip-audit zero, Rust core zero, due segnalazioni server e due desktop; Gitleaks ancora bloccante. Nessuna revisione indipendente AgID completata.

La documentazione r556 falliva sul test strutturale FTPS storico che pretendeva ancora l'helper Python. Ora il test verifica il rifiuto della vecchia evidenza e usa una fixture strutturale distinta con hash dei file nativi correnti, controllando rifiuto di pin mancanti, hash errato, helper ritirato e marker incompleto. Archivio storico, inventario autorevole e validatore produttivo invariati. Nuova riconciliazione richiesta.

La matrice r553 ha 13 job riusciti e uno annullato (macOS ARM64). GitHub ha accettato il retry mirato di quel job; non è ancora un successo. Il vincolo di stesso tentativo rimane invariato e può richiedere un tentativo completo. Nessun cambiamento applicativo, lockfile o deroga al gate. Nessuna RC.
