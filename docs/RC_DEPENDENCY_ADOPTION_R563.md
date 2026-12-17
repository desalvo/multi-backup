# r563 — Verified desktop and server dependency adoption / Adozione verificata

## English

Development branch only. The five successful r562 jobs ran against 37c075c2365c18582aebc648709ae9f5e88fda41 with isolated candidate inputs. Their GitHub artifact ZIP digests, receipt file hashes, source commit, component, and platform were verified before adoption; the six canonical source/manifest/lock files match their tested SHA-256 exactly. See [the structured receipt](RC_DEPENDENCY_ADOPTION_R563.json) and the one-shot `python scripts/ci/check-r563-dependency-adoption.py` from the exact r563 checkout.

| Qualification | r562 result | Run |
|---|---|---|
| Linux desktop | 26 regression tests, Xvfb native window, 11 ordered pages, strict audit zero | [49930129974](https://github.com/desalvo/multi-backup/actions/runs/49930129974) |
| macOS ARM64 and Intel | 9 tests each, real native window, 11 pages each, strict audits zero | same |
| Windows x64 | 9 tests, real pinned Mesa LLVMpipe window, 11 pages, strict audit zero | same |
| OIDC server | 8 compiled crypto/transport tests plus actual HTTPS IdP through hardened single-node routes; strict audit zero | [49930129989](https://github.com/desalvo/multi-backup/actions/runs/49930129989) |

Desktop: eframe 0.38.1 with the tested root-panel and WARP source port, unchanged platform renderer features and aligned DX12 binding graph. The 436-package lock is byte-identical on all four runners; Linux and both macOS receipts bind the canonical LF manifest/source; Windows checkout line endings differ. The exact same tested lock is adopted with the canonical files. Server: 332-package lock, reqwest 0.12.28 rustls, jsonwebtoken 12.0.0 AWS-LC, real signature verification, exact issuer/audience/nonce, bounded verified HTTPS, PKCE, protected credential use. This replacement intentionally accepts configured code/S256/client_secret_basic providers and supported asymmetric JWS, with one configured audience; compatibility with other real IdPs is not established. The ephemeral fixture CA is test-only and cannot enter the operational trust configuration. The candidate comments are retained to preserve exact source bytes.

The two former migration workflows now qualify the **committed** graph, use `--locked` metadata and builds, retain strict audits and real runtime tests, and fail if tracked inputs change. Historical preparation tools remain for reproducibility only. The separate installer workflow invokes actual DEB installation and restore, both mounted and installed macOS DMGs, and Windows Inno installation/runtime; it uses locked build commands and disables all installer artifact uploads. Existing reusable workflow callers retain their default artifact behavior. This qualification is non-publishing and remains pending for r563 until its runs complete.

The previous 156/156 result is exact **scoped historical** evidence, not operational role promotion. Changed product/workflow pins need fresh matching evidence. No claim is made for Microsoft WARP field rendering, external/replicated IdPs, notarization, production signing, or installer acceptance until verified. Gitleaks historical finding remains unresolved; no waiver, suppression or history rewrite. All 18 AgID independent reviews remain pending; no merge, tag, release or production CI approval.

## Italiano

Solo ramo di sviluppo. I cinque job r562 hanno collaudato i candidati isolati; prima dell'adozione sono stati verificati i digest GitHub dei cinque ZIP, le ricevute, i file e il commit sorgente. I sei file operativi adottati corrispondono esattamente agli SHA-256 collaudati. Il lock desktop (436 pacchetti) è identico su Linux, Windows e sui due macOS; manifest e sorgente LF canonici sono quelli dei tre runner Unix. Il lock server (332 pacchetti) e il nuovo sorgente OIDC sono quelli del job HTTPS riuscito.

Vengono rimossi dal grafo desktop paste/ttf-parser e dal server chrono/rsa/openidconnect/oauth2. Il nuovo OIDC usa reqwest/rustls e jsonwebtoken/AWS-LC; richiede i provider compatibili con code/S256/client_secret_basic, JWS asimmetrico supportato e un'audience configurata. La compatibilità con IdP reali esterni e replica non è ancora qualificata. I gate effettuano build e test sul grafo Git immutato con `--locked`, audit senza eccezioni e GUI/HTTPS reali. Lo stesso ciclo verifica installazioni DEB, DMG ARM/Intel ed EXE Inno, senza caricare o pubblicare installer.

L'esito 156/156 è una riconciliazione storica e circoscritta, non una promozione dei ruoli operativi. Restano aperti Gitleaks, WARP sul campo, IdP esterno/replicato, firma/notarizzazione e le 18 revisioni indipendenti AgID. Le CI r563 e i relativi esiti devono essere verificati. Nessun merge, tag, release o approvazione production CI.
