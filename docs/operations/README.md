# Operational documentation and architecture atlas

The operational handbook is organized by actual task, not release notes. The user/admin guide contains a general workflow, access model, retention and restore instructions, a provider-by-provider workflow, the compiled role matrix and an appendix of exact CLI usage. The architecture atlas reconstructs the documented architecture and operation diagrams, including the independent plugin lifecycle candidate. IT/EN versions are generated together.

- provider-workflows.json: localized operational procedures for **every** compiled provider ID.
- general-guide.json: common server, native, user and admin workflows.
- architecture.json: localized explanations and 21 reconstructed conceptual diagrams; preserve explicit qualification boundaries.
- scripts/build_operational_manuals.py: validates catalog coverage, CLI names, role stages and generates PDFs, source SHA and digest manifest.
- .github/workflows/operational-documentation.yml: runs on pushes and PRs and uploads PDFs and current readiness. The PR review check is a guardrail, not an automatic proof that prose is correct.

## Required developer process

On each user-visible change, update the relevant IT and EN procedure, compatibility/stability information, architecture diagram when applicable, general instructions and any affected screenshot. If genuinely no user-visible/documentation impact, write a specific rationale in REVIEW.md. Do not approve a PR merely because regenerated PDFs compile. Read the affected pages and check layout, instructions and qualification. The runtime catalog is authoritative for role stages, IDs and access class. An adapter linked into the core has the core version until an independent release exists. Do not invent independent versions, credential contents, UI buttons or field qualification.

Run on the source you deploy:
```sh
cargo build --locked --manifest-path rust/Cargo.toml --bin multi-backup-native
rust/target/debug/multi-backup-native plugins list --json > /tmp/mb-catalog.json
python3 scripts/build_operational_manuals.py --catalog /tmp/mb-catalog.json --out documentation --sha "$(git rev-parse HEAD)"
```

Install reportlab and DejaVu Sans fonts as in CI. The PDF manifest binds the four outputs and editorial inputs to the compiled catalog and exact source SHA. The default published manuals must be copied from the verified artifact for the release's source SHA, never from an older preview. Until the documentation and release gates are integrated and pass, existing published manuals remain the default. Do not publish production credentials, private diagrams or secrets. Existing photographic manuals and screenshots are retained; this operational edition complements them with exact provider steps and architecture diagrams. The new atlas recreates all diagram topics recovered in this cycle; not every historical graphic asset was recoverable verbatim.
