#!/bin/bash
# Single-use, empty emulator on an isolated GitHub-hosted Linux runner.
set -euo pipefail
test "$RUNNER_ENVIRONMENT" = github-hosted
test "$RUNNER_OS" = Linux
export ANDROID_AVD_HOME="$RUNNER_TEMP/play-avd"
mkdir -m 700 "$ANDROID_AVD_HOME"
sdk="$ANDROID_HOME/cmdline-tools/latest/bin"
image="system-images;android-36;google_apis;x86_64"
"$sdk/sdkmanager" "emulator" "platform-tools" "$image"
echo no | "$sdk/avdmanager" create avd --name PlayTest --package "$image" --device pixel_6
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
"$ANDROID_HOME/emulator/emulator" -avd PlayTest -port 5554 -no-window -no-snapshot \
    -no-boot-anim -no-audio -gpu swiftshader -camera-back none -camera-front none \
    > "$RUNNER_TEMP/play-emulator.log" 2>&1 &
pid=$!
adb start-server
for second in {1..120}; do
    kill -0 "$pid"
    if [[ $(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]]; then break; fi
    sleep 3
done
test "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1
adb shell input keyevent 82
adb shell wm dismiss-keyguard
adb install "$RUNNER_TEMP/play-smoke.apk"
app=eu.desalvo.multibackup.mobile
adb shell am start -W -n "$app/eu.desalvo.multibackup.mobile.MainActivity"
for attempt in {1..10}; do
    sleep 3
    adb shell pidof "$app"
    if adb shell uiautomator dump /sdcard/screen.xml &&
        adb exec-out cat /sdcard/screen.xml > "$RUNNER_TEMP/screen.xml" &&
        grep -Fq "package=\"$app\"" "$RUNNER_TEMP/screen.xml" &&
        grep -Eq 'Quick guide|Guida rapida' "$RUNNER_TEMP/screen.xml"; then
        adb exec-out screencap -p > play-candidate/Android-16.png
        test "$(stat -c%s play-candidate/Android-16.png)" -gt 10000
        (cd play-candidate && sha256sum Android-16.png >> SHA256SUMS)
        exit 0
    fi
done
echo 'Expected first screen did not appear' >&2
exit 1
