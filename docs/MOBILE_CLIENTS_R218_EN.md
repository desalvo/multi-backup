# Multi Backup remote console for Mac, iPhone, iPad and Android

For [Google Play closed testing](GOOGLE_PLAY.md), use a signed bundle with the final console ID. Exclude preview APKs.

Use a trusted HTTPS server origin. Log in using the existing server account and log out before changing servers. WebKit uses an ephemeral data store. Android requests cookie, cache and storage removal on server change. Keep server authorization and the server Content Security Policy enabled. WebView filters alone do not control every redirect. The server executes all jobs and retains the provider and backup keys.

r665 verifies executable architectures when creating the console archives and again before TestFlight export. Require exactly arm64 on iOS and both arm64 and x86_64 on Mac. If verification fails, wait for a successful rebuild. Never reuse the TestFlight request from r664.

r666 requests XML from codesign when inspecting the Mac console. The signed entitlements must enable only the sandbox and outbound client access. Use only the request associated with the commit that passed the entire console workflow.

## First connection on iPhone, iPad and Android

Choose IT, EN or the device language in the upper corner. The choice applies to setup. The server console keeps its own language. Open **Quick guide** for an example address or **About Multi Backup** for version, build and local storage details. Both work before login and offline. On wider screens the form appears beside the artwork.

Enter the HTTPS origin, for example `https://backup.example.org:8443`. Tap **Connect** or use the keyboard action. Enter credentials only in the console. Sign out before switching servers.

To review a commit marked `[welcome-check]`, inspect the iPhone, iPad and Android results in Multi Backup console. Each device saves a separate screenshot with the source SHA. Both simulators use the same verified app. These checks do not upload builds to Apple.

## Apple export declaration and previous uploads

From r669 both Apple console targets set the Boolean `ITSAppUsesNonExemptEncryption` to false. The console uses system HTTPS through WebKit. Backup encryption happens on the server. CI verifies the built and extracted property lists. Review [Apple’s guidance](https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations) when changing cryptographic code or libraries.

The change affects future builds. Complete the questionnaire for iOS 675.1 separately if requested. [Attempt 2 on r668](https://github.com/desalvo/multi-backup/actions/runs/53283887625/job/165028651919) uploaded only Mac 676.1. Check Apple processing for each platform under TestFlight build uploads. Do not retry an upload to update the design or metadata without fresh authorization. Use `[testflight-mac-only]` only for Mac recovery commits.

## Build and internal testing

The console build workflow checks the Xcode 27 SDK, iOS 16+ device and simulator apps, a native sandboxed macOS 13+ app for Intel and Apple Silicon, and Android 8+ packages. Use XcodeGen after running `xcrun swift mobile/ios/icons.swift` from the repository root. See the [Italian guide](MOBILE_CLIENTS_R218_IT.md) for commands and detailed iPhone instructions.

1. Register the explicit ID `eu.desalvo.multibackup.mobile`. Create one App Store Connect record for iOS and macOS and an internal tester group. Apple Distribution can be managed by the team in the cloud. Each app needs its own registration and provisioning. Leave the Developer ID environment for the Rust desktop and agent untouched.
2. Protect `apple-testflight` with only `desalvo` as reviewer and only `ci/xcode-27` permitted. Allow owner review and disable admin bypass. Use environment variables `APPLE_TEAM_ID`, `ASC_KEY_ID` and `ASC_ISSUER_ID` (team issuer UUID). Store only the locally Base64-encoded .p8 in `ASC_PRIVATE_KEY_BASE64`. A dedicated team key can be revoked independently but still has account-wide scope for its role. Grant the minimum permissions required for signing, profiles and uploads.
3. Wait for successful console CI. In repository variables set `TESTFLIGHT_REQUEST` to the value shown by the first TestFlight run. Use `mac-RUN_ID-2` for Mac recovery. Reserve `internal-RUN_ID-2` for authorized two-platform uploads on other commits. Re-run all jobs without debug, inspect the source, artifact and build in the plan, then approve the deployment. Check processing, export compliance and internal groups in App Store Connect. An accepted upload is only the first step. If one platform is missing, use `ios-RUN_ID-N` or `mac-RUN_ID-N` for the next attempt N. Avoid a duplicate upload. Use a new source build after seven days.
4. From the green console build download the Android preview and unsigned artifact. Check SOURCE_SHA and SHA256SUMS. Install only `MultiBackup-Android-preview.apk`. The preview package has a separate ID and an ephemeral debug signing identity. Reinstallation may require removing the earlier preview. No Play upload or durable production key.

The client workflows are independent of the desktop and agent RC gates. External SSO handoff, offline work, notifications and physical-device acceptance remain open. No public release or production qualification.

## Cloud Drive browser

The shared Rust server responsive console includes a Cloud Drive browser with authenticated provider listing and directory navigation, bounded downloads and separately authorized upload/exact-file delete. iPhone, iPad and Android do not mount remote FUSE drives locally; their UI accesses the server. Browsing cloud files is not the same as browsing inside encrypted age backup manifests. See [technical cloud guide (Italian)](CLOUD_DRIVES_MOUNT_RESTORE_R218_IT.md).
