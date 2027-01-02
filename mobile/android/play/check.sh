#!/usr/bin/env bash
# Use a throwaway key only for CI verification. Retain the unsigned input.
set -euo pipefail
umask 077
bundle=mobile/android/app/build/outputs/bundle/release/app-release.aab
test -s "$bundle"
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
jar="$temp/bundletool.jar"
curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
  --max-time 180 --retry 3 https://github.com/google/bundletool/releases/download/1.18.3/bundletool-all-1.18.3.jar -o "$jar"
echo "a099cfa1543f55593bc2ed16a70a7c67fe54b1747bb7301f37fdfd6d91028e29  $jar" | sha256sum -c -
java -jar "$jar" validate --bundle="$bundle"
java -jar "$jar" dump manifest --bundle="$bundle" --module=base > "$temp/manifest.xml"
python3 mobile/android/play/verify.py "$temp/manifest.xml" "$PLAY_VERSION_CODE" "$bundle"
export CHECK_PASSWORD="$(openssl rand -hex 24)"
keytool -genkeypair -storetype PKCS12 -keystore "$temp/ci.p12" -storepass:env CHECK_PASSWORD \
  -alias ci -keyalg RSA -keysize 3072 -dname "CN=CI ephemeral test" -validity 2
jarsigner -keystore "$temp/ci.p12" -storepass:env CHECK_PASSWORD \
  -signedjar "$temp/test.aab" "$bundle" ci
jarsigner -J-Duser.language=en -verify "$temp/test.aab" > "$temp/result"
grep -Fq 'jar verified.' "$temp/result"
printf '%s\n' "$CHECK_PASSWORD" > "$temp/pass"
java -jar "$jar" build-apks --bundle="$bundle" --output="$temp/test.apks" --mode=universal \
  --ks="$temp/ci.p12" --ks-key-alias=ci --ks-pass="file:$temp/pass" --key-pass="file:$temp/pass"
unzip -p "$temp/test.apks" universal.apk > "$RUNNER_TEMP/play-smoke.apk"
sdk="$ANDROID_HOME/build-tools/35.0.0"
"$sdk/apksigner" verify "$RUNNER_TEMP/play-smoke.apk"
"$sdk/zipalign" -c -P 16 4 "$RUNNER_TEMP/play-smoke.apk"
mkdir play-candidate
cp "$bundle" play-candidate/eu.desalvo.multibackup.mobile-unsigned.aab
cp "$temp/manifest.xml" play-candidate/manifest.xml
cd play-candidate
printf '%s\n' "$GITHUB_SHA" > SOURCE_SHA
printf '%s\n' "$PLAY_VERSION_CODE" > VERSION_CODE
sha256sum *.aab manifest.xml SOURCE_SHA VERSION_CODE > SHA256SUMS
cat SHA256SUMS
