#!/bin/bash
# Single-use, empty emulator on an isolated GitHub-hosted Linux runner.
set -euo pipefail
test "$RUNNER_ENVIRONMENT" = github-hosted
test "$RUNNER_OS" = Linux
export ANDROID_AVD_HOME="$RUNNER_TEMP/mb-avd"
mkdir -m 700 "$ANDROID_AVD_HOME"
sdk="$ANDROID_HOME/cmdline-tools/latest/bin"
image="system-images;android-35;google_apis;x86_64"
"$sdk/sdkmanager" "emulator" "platform-tools" "$image"
echo no | "$sdk/avdmanager" create avd --name MBWelcome --package "$image" --device pixel_6
export ANDROID_SERIAL=emulator-5554
# Scope KVM access to this runner user, restoring the original ACL at exit.
acl=""
cleanup() {
    if [[ -n ${pid:-} ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" || true
    fi
    if [[ -n $acl ]]; then sudo -n setfacl --set-file=- /dev/kvm <<< "$acl"; fi
}
trap cleanup EXIT
if [[ ! -w /dev/kvm && -c /dev/kvm ]]; then
    if ! command -v getfacl >/dev/null; then
        sudo -n apt-get update -qq
        sudo -n apt-get install -y --no-install-recommends acl
    fi
    acl="$(getfacl -cn /dev/kvm)"
    sudo -n setfacl -m "u:$(id -u):rw" /dev/kvm
fi
"$ANDROID_HOME/emulator/emulator" -avd MBWelcome -port 5554 -no-window -no-snapshot \
    -no-boot-anim -no-audio -gpu swiftshader_indirect -camera-back none -camera-front none \
    > "$RUNNER_TEMP/mb-emulator.log" 2>&1 &
pid=$!
adb start-server
for second in {1..120}; do
    kill -0 "$pid"
    if [[ $(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]]; then break; fi
    sleep 3
done
test "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1
adb shell input keyevent 82
adb install mobile-artifacts/MultiBackup-Android-preview.apk
app=eu.desalvo.multibackup.mobile.preview
adb shell am start -W -n "$app/eu.desalvo.multibackup.mobile.MainActivity"
sleep 6
adb shell pidof "$app"
adb shell uiautomator dump /sdcard/mb.xml
adb exec-out cat /sdcard/mb.xml > "$RUNNER_TEMP/welcome.xml"
grep -q 'Multi Backup' "$RUNNER_TEMP/welcome.xml"
grep -q 'android.widget.EditText' "$RUNNER_TEMP/welcome.xml"
grep -Eq 'Guida rapida|Quick guide' "$RUNNER_TEMP/welcome.xml"
grep -Eq 'Informazioni|About Multi Backup' "$RUNNER_TEMP/welcome.xml"
mkdir welcome-android
adb exec-out screencap -p > welcome-android/Android.png
test "$(stat -c%s welcome-android/Android.png)" -gt 50000
printf '%s\n' "$GITHUB_SHA" > welcome-android/SOURCE_SHA
