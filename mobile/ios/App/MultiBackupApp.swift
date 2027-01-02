import SwiftUI
import WebKit
#if os(macOS)
import AppKit
typealias ConsoleRepresentable = NSViewRepresentable
#else
import UIKit
typealias ConsoleRepresentable = UIViewRepresentable
#endif

@main
struct MultiBackupApp: App {
    var body: some Scene {
        #if os(macOS)
        Window("Multi Backup", id: "console") {
            ServerConsoleView().frame(minWidth: 560, minHeight: 420)
        }
        .defaultSize(width: 1080, height: 740)
        #else
        WindowGroup {
            ServerConsoleView()
        }
        #endif
    }
}

struct ServerConsoleView: View {
    @AppStorage("serverOrigin") private var origin = ""
    @State private var entered = "https://"
    @State private var validationError = ""

    private func canonicalOrigin(_ input: String) -> String? {
        guard let url = URLComponents(string: input.trimmingCharacters(in: .whitespacesAndNewlines)),
              url.scheme?.lowercased() == "https",
              let host = url.host, !host.isEmpty,
              url.user == nil, url.password == nil,
              (1...65535).contains(url.port ?? 443), !host.contains("%"),
              url.percentEncodedHost?.contains("%") == false,
              url.query == nil, url.fragment == nil,
              url.path.isEmpty || url.path == "/" else { return nil }
        var canonical = URLComponents()
        canonical.scheme = "https"
        canonical.host = host.lowercased()
        canonical.port = url.port == 443 ? nil : url.port
        return canonical.url?.absoluteString
    }

    var body: some View {
        NavigationStack {
            Group {
                if origin.isEmpty || canonicalOrigin(origin) != origin {
                    Form {
                        Section("Connessione al server") {
                            TextField("https://backup.example.org", text: $entered)
                                #if os(iOS)
                                .keyboardType(.URL)
                                .textContentType(.URL)
                                .textInputAutocapitalization(.never)
                                #endif
                                .autocorrectionDisabled()
                                .accessibilityLabel("Indirizzo HTTPS server")
                            Button("Connetti") {
                                if let target = canonicalOrigin(entered) {
                                    validationError = ""
                                    origin = target
                                } else {
                                    validationError = "Indica solo l'origine HTTPS del server, senza credenziali, percorso o query."
                                }
                            }
                        }
                        Section {
                            Text("Le operazioni di backup avvengono sul server. Questa app visualizza la stessa console web, adattata a Mac, iPhone e iPad.")
                                .foregroundStyle(.secondary)
                        }
                        if !validationError.isEmpty {
                            Section {
                                Text(validationError).foregroundStyle(.red)
                            }
                        }
                    }
                    .formStyle(.grouped)
                } else {
                    RemoteServerWebView(origin: origin)
                        .id(origin)
                }
            }
            .navigationTitle("Multi Backup")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                if !origin.isEmpty {
                    ToolbarItem(placement: .primaryAction) {
                        Button("Server") {
                            entered = origin
                            origin = ""
                        }
                    }
                }
            }
        }
    }
}

struct RemoteServerWebView: ConsoleRepresentable {
    let origin: String

    func makeCoordinator() -> Coordinator {
        Coordinator(origin: origin)
    }

    #if os(macOS)
    func makeNSView(context: Context) -> WKWebView { makeWebView(context.coordinator) }
    func updateNSView(_ webView: WKWebView, context: Context) { }
    #else
    func makeUIView(context: Context) -> WKWebView { makeWebView(context.coordinator) }
    func updateUIView(_ webView: WKWebView, context: Context) { }
    #endif

    private func makeWebView(_ delegate: Coordinator) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        let webView = WKWebView(frame: .zero, configuration: config)
        webView.navigationDelegate = delegate
        webView.allowsBackForwardNavigationGestures = true
        #if os(iOS)
        webView.scrollView.contentInsetAdjustmentBehavior = .automatic
        #endif
        if let url = URL(string: origin + "/") {
            webView.load(URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData))
        }
        return webView
    }

    @MainActor final class Coordinator: NSObject, WKNavigationDelegate {
        private let origin: URLComponents

        init(origin: String) {
            self.origin = URLComponents(string: origin)!
        }

        func webView(_ webView: WKWebView,
                     decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
            guard let target = action.request.url else {
                decisionHandler(.cancel)
                return
            }
            if target.absoluteString == "about:blank" {
                decisionHandler(.allow)
                return
            }
            guard let components = URLComponents(url: target, resolvingAgainstBaseURL: false),
                  components.scheme?.lowercased() == "https",
                  components.user == nil, components.password == nil,
                  let destination = components.host, !destination.isEmpty,
                  components.percentEncodedHost?.contains("%") == false,
                  (1...65535).contains(components.port ?? 443) else {
                decisionHandler(.cancel)
                return
            }
            if destination.lowercased() == origin.host?.lowercased() &&
                (components.port ?? 443) == (origin.port ?? 443) {
                decisionHandler(.allow)
            } else {
                // Only deliberate external link clicks leave the authenticated WebView.
                if action.navigationType == .linkActivated && action.sourceFrame.isMainFrame {
                    #if os(macOS)
                    NSWorkspace.shared.open(target)
                    #else
                    UIApplication.shared.open(target)
                    #endif
                }
                decisionHandler(.cancel)
            }
        }
    }
}
