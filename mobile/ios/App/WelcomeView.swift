#if os(iOS)
import SwiftUI
import UIKit

/// Draw the small welcome symbols locally, without an icon font or remote assets.
private struct Mark: Shape {
    enum Kind { case cloud, globe, book, info, next, arrow }
    let kind: Kind

    func path(in rect: CGRect) -> Path {
        var p = Path()
        func move(_ x: CGFloat, _ y: CGFloat) { p.move(to: CGPoint(x: x, y: y)) }
        func line(_ x: CGFloat, _ y: CGFloat) { p.addLine(to: CGPoint(x: x, y: y)) }
        switch kind {
        case .cloud:
            move(8, 19)
            p.addCurve(to: CGPoint(x: 6, y: 9), control1: CGPoint(x: 0, y: 19), control2: CGPoint(x: 0, y: 10))
            p.addCurve(to: CGPoint(x: 19, y: 10), control1: CGPoint(x: 7, y: 1), control2: CGPoint(x: 18, y: 2))
            p.addCurve(to: CGPoint(x: 16, y: 19), control1: CGPoint(x: 24, y: 11), control2: CGPoint(x: 24, y: 19))
            move(12, 21); line(12, 11); move(8.5, 14.5); line(12, 11); line(15.5, 14.5)
        case .globe:
            p.addEllipse(in: CGRect(x: 2, y: 2, width: 20, height: 20))
            p.addEllipse(in: CGRect(x: 8, y: 2, width: 8, height: 20))
            move(2, 12); line(22, 12)
        case .book:
            move(12, 6); line(9, 4.5); line(2, 4.5); line(2, 18); line(9, 18)
            line(12, 20); line(15, 18); line(22, 18); line(22, 4.5); line(15, 4.5)
            line(12, 6); line(12, 20)
        case .info:
            p.addEllipse(in: CGRect(x: 2, y: 2, width: 20, height: 20))
            move(12, 7); line(12, 7.3); move(11, 11); line(12, 11); line(12, 17)
        case .arrow, .next:
            if kind == .arrow { move(3, 12); line(20, 12); move(14, 6); line(20, 12); line(14, 18) }
            else { move(9, 5); line(16, 12); line(9, 19) }
        }
        return p.applying(CGAffineTransform(scaleX: rect.width / 24, y: rect.height / 24))
    }
}

struct WelcomeView: View {
    let connect: (String) -> Bool
    @State private var address = ""
    @State private var invalid = false
    @State private var page: HelpPage?
    @FocusState private var editing: Bool
    @AppStorage("welcomeLanguage") private var language = "auto"
    @Environment(\.dynamicTypeSize) private var typeSize
    private enum HelpPage: Int, Identifiable {
        case guide, about
        var id: Int { rawValue }
    }
    private let ink = Color(red: 0.045, green: 0.14, blue: 0.23)
    private let blue = Color(red: 0.02, green: 0.32, blue: 0.55)
    private let muted = Color(red: 0.30, green: 0.39, blue: 0.46)
    private let paper = Color(red: 0.967, green: 0.981, blue: 0.992)
    private var italian: Bool {
        language == "it" || (language == "auto" && Locale.preferredLanguages.first?.hasPrefix("it") == true)
    }
    private func tr(_ it: String, _ en: String) -> String { italian ? it : en }
    private var guide: String { tr("Guida rapida", "Quick guide") }
    private var about: String { tr("Informazioni", "About Multi Backup") }
    private var server: String { tr("Indirizzo del server", "Server address") }
    private var error: String {
        tr("Usa https://nome-server e, se serve, la porta. Rimuovi percorsi e credenziali.",
           "Use https://server-name and an optional port. Remove paths and credentials.")
    }

    private func symbol(_ kind: Mark.Kind, _ size: CGFloat) -> some View {
        Mark(kind: kind).stroke(style: StrokeStyle(lineWidth: size * 0.08, lineCap: .round, lineJoin: .round))
            .frame(width: size, height: size).accessibilityHidden(true)
    }

    private var header: some View {
        HStack(spacing: 10) {
            symbol(.cloud, 35).foregroundColor(Color(red: 0.34, green: 0.9, blue: 1))
            Text("Multi Backup").font(.title2.bold()).tracking(-0.6)
                .lineLimit(1).minimumScaleFactor(0.7)
            Spacer(minLength: 0)
            Menu {
                Picker(tr("Lingua", "Language"), selection: $language) {
                    Text(tr("Automatica", "Automatic")).tag("auto")
                    Text("Italiano").tag("it")
                    Text("English").tag("en")
                }
            } label: {
                HStack(spacing: 7) {
                    symbol(.globe, 17)
                    Text(italian ? "IT" : "EN").font(.subheadline.bold())
                }
                .padding(.horizontal, 14).frame(minHeight: 44)
                .background(.black.opacity(0.35), in: Capsule())
                .overlay(Capsule().stroke(.white.opacity(0.36)))
            }
            .accessibilityLabel(tr("Lingua della schermata iniziale", "Welcome screen language"))
            .accessibilityValue(italian ? "Italiano" : "English")
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .foregroundStyle(.white).tint(.white)
    }

    private func row(_ section: HelpPage, _ title: String, _ detail: String) -> some View {
        Button {
            editing = false
            page = section
        } label: {
            HStack(spacing: 14) {
                symbol(section == .guide ? .book : .info, 23)
                    .foregroundColor(section == .guide ? blue : Color(red: 0.03, green: 0.39, blue: 0.32))
                    .frame(width: 44, height: 44)
                    .background(section == .guide ? blue.opacity(0.1) : Color.teal.opacity(0.15),
                                in: RoundedRectangle(cornerRadius: 13))
                VStack(alignment: .leading, spacing: 3) {
                    Text(title).font(.headline)
                    Text(detail).font(.subheadline).foregroundColor(muted)
                }.multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                symbol(.next, 17).foregroundColor(muted)
            }.padding(.vertical, 16).contentShape(Rectangle())
        }.buttonStyle(.plain)
    }

    private func submit() {
        let input = address.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !input.isEmpty else { return }
        if !connect(input) {
            invalid = true
            UIAccessibility.post(notification: .announcement, argument: error)
        }
    }

    private var panel: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(tr("Collegati al server", "Connect to server"))
                .font(.largeTitle.bold()).tracking(-1.1).fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            Text(server).font(.subheadline.weight(.semibold)).foregroundColor(muted)
                .padding(.top, 24).padding(.bottom, 8)
            HStack(spacing: 10) {
                symbol(.globe, 20).foregroundColor(muted)
                TextField("", text: $address, prompt: Text("https://backup.example.org").foregroundColor(muted))
                    .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                    .textContentType(.URL).submitLabel(.go).focused($editing)
                    .accessibilityLabel(server).accessibilityIdentifier("server-address")
                    .onChange(of: address) { _ in invalid = false }
                    .onSubmit(submit)
            }
            .padding(.horizontal, 15).frame(minHeight: 54)
            .background(.white, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14)
                .stroke(invalid ? Color.red : (editing ? blue : muted.opacity(0.45)), lineWidth: editing ? 2 : 1))
            if invalid {
                Text(error).font(.subheadline).foregroundColor(Color(red: 0.65, green: 0.12, blue: 0.08))
                    .fixedSize(horizontal: false, vertical: true).padding(.top, 8)
            }
            Button(action: submit) {
                HStack(spacing: 12) {
                    Text(tr("Connetti", "Connect")).font(.headline)
                    symbol(.arrow, 22)
                }
                .frame(maxWidth: .infinity, minHeight: 54).foregroundStyle(.white)
                .background(blue, in: RoundedRectangle(cornerRadius: 14))
            }
            .disabled(address.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            .opacity(address.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? 0.81 : 1)
            .accessibilityIdentifier("connect").padding(.top, 14).padding(.bottom, 15)
            row(.guide, guide, tr("Indirizzo, rete e certificato", "Address, network and certificate"))
            Divider()
            row(.about, about, tr("Versione e dati sul dispositivo", "Version and data on this device"))
        }
        .foregroundColor(ink).tint(blue)
        .padding(.horizontal, 24).padding(.top, 28).padding(.bottom, 12)
        .background(paper, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
        .environment(\.colorScheme, .light)
    }

    private func help(_ item: HelpPage) -> some View {
        let info = Bundle.main.infoDictionary ?? [:]
        let version = info["CFBundleShortVersionString"] as? String ?? "—"
        let build = info["CFBundleVersion"] as? String ?? "—"
        return NavigationStack {
            List {
                if item == .guide {
                    Section(server) {
                        Text(tr("Chiedi l’indirizzo HTTPS all’amministratore. Inserisci solo il nome del server con il prefisso https:// e l’eventuale porta.",
                                "Ask your administrator for the HTTPS address. Enter only the https:// prefix, server name and optional port."))
                        Text("https://backup.example.org:8443").font(.callout.monospaced())
                    }
                    Section(tr("Connessione", "Connection")) {
                        Text(tr("Per un server privato collegati alla sua rete o alla VPN. Se il certificato non è valido contatta l’amministratore.",
                                "For a private server, join its network or VPN. Contact your administrator if the certificate is invalid."))
                        Text(tr("Accedi nella console. Per cambiare server esci dall’account e tocca Server.",
                                "Sign in on the console. To switch servers, sign out and tap Server."))
                    }
                } else {
                    Section("Multi Backup") {
                        Text(tr("Versione ", "Version ") + version + " · Build " + build)
                        Text(tr("La console gestisce i backup sul server. Non esegue il backup del dispositivo.",
                                "This console manages server backups. It does not back up this device."))
                    }
                    Section(tr("Privacy", "Privacy")) {
                        Text(tr("L’app ricorda il server e la lingua. La sessione WebKit è temporanea. Le chiavi dei backup restano sul server.",
                                "The app remembers your server and language. The WebKit session is temporary. Backup keys stay on the server."))
                    }
                }
            }
            .navigationTitle(item == .guide ? guide : about).navigationBarTitleDisplayMode(.inline)
            .toolbar { Button(tr("Fine", "Done")) { page = nil } }
        }
    }

    var body: some View {
        GeometryReader { geo in
            let wide = geo.size.width >= 700 && !typeSize.isAccessibilitySize
            let hero = min(420, max(180, geo.size.height * 0.39))
            ZStack(alignment: .top) {
                paper.ignoresSafeArea()
                Image("ServerRoom").resizable().scaledToFill()
                    .frame(width: geo.size.width, height: wide ? geo.size.height + geo.safeAreaInsets.top + geo.safeAreaInsets.bottom : hero + geo.safeAreaInsets.top)
                    .clipped().overlay(LinearGradient(colors: [.black.opacity(0.55), .clear], startPoint: .top, endPoint: .center))
                    .offset(y: -geo.safeAreaInsets.top).accessibilityHidden(true)
                ScrollView {
                    VStack(spacing: 0) {
                        header.padding(.horizontal, wide ? 44 : 22).padding(.top, 14)
                        if wide {
                            HStack {
                                Spacer(minLength: 0)
                                panel.frame(width: min(460, geo.size.width * 0.56))
                            }
                            .frame(minHeight: max(0, geo.size.height - 110))
                            .padding(.horizontal, 44).padding(.vertical, 22)
                        } else {
                            panel.padding(.top, max(30, hero - 86))
                                .background(alignment: .bottom) {
                                    paper.padding(.top, max(30, hero - 86) + 32)
                                }
                        }
                    }
                }.scrollDismissesKeyboard(.interactively)
            }
            .frame(width: geo.size.width, height: geo.size.height, alignment: .top)
        }
        .preferredColorScheme(.dark)
        .sheet(item: $page, content: help)
    }
}
#endif
