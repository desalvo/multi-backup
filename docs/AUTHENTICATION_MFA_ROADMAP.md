# Shared provider authentication and MFA broker / Autenticazione e MFA dei provider

**Status / Stato: PLANNED, not implemented or qualified.** RC foundations apply to current routes where needed, while the 25 identity modules are post-RC. Never certify unattended support if interactive MFA is unavoidable.

## 1. Supported authorization / Autorizzazione supportata

Prefer service identities, scoped API tokens, short-lived OAuth access tokens and refresh tokens only where the provider allows them. Native apps use system browser authorization-code + PKCE, state and exact callback binding (RFC 8252); headless devices may use RFC 8628 device authorization only if supported. Validate issuer, audience, tenant/account, HTTPS origin and expiry. Respect provider throttling, consent, revocation and challenge lifetimes. No arbitrary login-page injection, password interception, CAPTCHA/MFA bypass or scraping private APIs.

IT: preferire credenziali tecniche a privilegi minimi; in alternativa usare login ufficiale nel browser o device flow. MFA TOTP/HOTP, email/SMS, push, passkey/FIDO2 o chiave hardware rimangono gestiti dal provider, se supportati. Nessun codice MFA memorizzato o riutilizzato; non estrarre segreti dagli autenticatori per automatizzare login. Non proporre SMS/email come alternativa se il provider non li consente.

## 2. State machine / Stati del job

QUEUED -> AUTHENTICATING -> RUNNING -> VERIFYING -> SUCCEEDED.
AUTHENTICATING -> AWAITING_AUTHENTICATION -> AUTHENTICATING (only authorized, fresh challenge).
RUNNING -> AWAITING_AUTHENTICATION only after safe checkpoint, release worker/transfer and destination mutation locks, reconcile uncertain writes and recheck source/target identities. If resumability is not proven, restart from a safe boundary without overwrite.
AWAITING_AUTHENTICATION -> EXPIRED / CANCELLED / FAILED_AUTH; never success.
Persist challenge metadata only (job, provider, account/tenant, operator/role, nonce, expiry and checkpoint receipt); no OTP, passwords, bearer tokens or verification codes in job logs, notifications or ordinary database fields. One-use claim/CAS, single owner and bounded deadline; reject stale, cross-job and cross-tenant responses. On restart or HA failover reauthorize; no stale session reuse. A pending challenge consumes no worker slot.

IT: visualizzare In attesa di autenticazione; notifica senza segreti, autorizzazione da desktop, web, mobile o CLI, ripresa controllata o scadenza. Nessun retry cieco di scritture, nessun backup dichiarato riuscito senza verifica finale.

## 3. UI, CLI, notifications / Interfacce

Dashboard lists awaiting-auth tasks and explicit provider/account and expiry; action opens trusted vendor URL, or submits OTP only via supported provider challenge and authenticated TLS channel when required. Re-authenticate the operator, enforce RBAC and CSRF, require separate restore/raw approval; an MFA success is not restore authorization. CLI exposes safe interactive prompt via terminal, no secrets in argv or shell history. Remote client may approve only its assigned tenant/job. Notifications (email/push/webhook) carry opaque job ID and request to open Multi Backup, never secret/challenge response. Audit outcome, time and actor, not credentials.

## 4. Scheduler and credential custody / Schedulazione

Show unattended-capable vs interactive-required profiles; preflight before dispatch, prompt only once within bounded window. Refresh supported scoped tokens; revoke/rotate via provider, keep expiry/scopes visible. Store credentials using platform keychain or separately encrypted server secret store with explicit access controls and audit, no export of refresh tokens by default. Keep access tokens short-lived; use protected in-memory IPC, never command line/environment/logs. Separate auth secrets from backup encryption and recovery keys. For scheduled jobs requiring human MFA, notify, wait within configured TTL, record expired/failed authentication and trigger controlled next-run policy. Never repeatedly send push challenges or auto-approve. Disallow use of a vault's recovered seeds to defeat its own login. Recovery kit independent from backed-up IdP and backup host, explicitly opt in to identity data backup.

## 5. Plugin contract and qualification / Contratto e collaudi

Provider manifest declares methods, supported interactive flow, refresh and unattended capability, scopes and challenge types, not raw credentials. Signed broker controls auth and job transitions; provider-specific code receives only required authorized session/material through protected IPC. New APIs schema-versioned with backward compatibility; no new static bridge. Test mock IdP and real supported providers; PKCE/state mismatch, wrong issuer/account/tenant, replay, expiry, cancellation, revocation, denied MFA, cross-user access, rate limit, log redaction, worker restart/HA, safe checkpoint and independent restored data. Browser, desktop/mobile/CLI UX and unattended failure tested. Require exact-source evidence before any READY claim for the new capability.

References: RFC 8252 https://www.rfc-editor.org/rfc/rfc8252 ; RFC 8628 https://www.rfc-editor.org/rfc/rfc8628 .

## 6. Identity data safety / Sicurezza backup identità

Bitwarden portable password-protected export differs from account-restricted encrypted export. Vaultwarden server DB and attachments/configuration must be coordinated; privacyIDEA external encryption/signing keys may be outside the default backup and native restore may overwrite original files, so only restore into an isolated environment. No claim of portable backup for unsupported authenticator apps or hardware-bound credentials; no sandbox bypass. Encrypt secrets before persistent staging; explicit authorization and separate recovery key; verify with synthetic secrets without revealing them. Require independent recovery path for MFA used to access the backup itself.
