# Multi Backup remote console

Open a trusted HTTPS server origin on iPhone, iPad, Mac or Android. Sign in with an existing server account. Use **Server** to switch, and log out of the server first to invalidate its session. The Rust server enforces permissions and runs the backup jobs.

- SwiftUI and WKWebView on iOS/iPadOS 16+ and macOS 13+. The Mac client has a sandbox and outgoing network access. The Rust desktop and the system agent continue to use Developer ID.
- Java and Android WebView on Android 8+. The installable preview has a disposable signing key and its own package name.
- Use [Italian instructions](../docs/MOBILE_CLIENTS_R218_IT.md) or [English instructions](../docs/MOBILE_CLIENTS_R218_EN.md) for builds, internal testing and known gaps.

No public release. The clients do not import provider keys or install backup engines.
