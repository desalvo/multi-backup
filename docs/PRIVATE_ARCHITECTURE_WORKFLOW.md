# Confidential architecture workflow

Multi Backup is open-source, self-hosted software. The public GitHub repository
contains the complete source, public interfaces, security mechanisms, install
materials and reproducible software tests. No private repository, developer
account or developer-owned storage service is required to deploy or run it.

Confidential operator deployment documents belong in operator-controlled
private storage. Never commit them to the public repository, even encrypted.
The same prohibition applies to private generators, handoffs, real topology,
hostnames, network coordinates, secrets, tokens and recovery material. Public
CI must not read or export private architecture documents. The developer has
no universal account, master key, recovery access, or mandatory escrow.

Generate and encrypt operational documents locally, using owner-controlled
encryption (e.g. age or AES-256 R6 PDF); retain recovery material independently.
Never enter a decryption password in chat, Git, command arguments or CI.
Private Git visibility is not end-to-end encryption. For this project's
confidential documentation, the operator has authorized a separate private
repository; each independent installation chooses its own custody location.

Run `python scripts/check-confidential-artifacts.py` before public commits.
The guard rejects all tracked files under docs/private and known confidential
artifact names; it does not prove that other files are free of secrets.
History scanning and review remain mandatory. No file removal can guarantee
erasure of previously public copies.

Debian 12 Bookworm and Debian 13 Trixie remain supported native Rust DEB
preview targets, AMD64 and ARM64. Packages remain prerelease until relevant
release gates pass.
