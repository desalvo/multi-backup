#!/bin/bash
# Called from the repository root on an unprivileged Mac runner.
set -euo pipefail
out="$RUNNER_TEMP/console"
mkdir -p "$out"
build="$(python3 -I mobile/ios/archive.py number)"
project=mobile/ios/MultiBackupMobile.xcodeproj
for platform in ios mac; do
    if [[ $platform = ios ]]; then
        target=MultiBackupMobile
        destination='generic/platform=iOS'
    else
        target=MultiBackupMac
        destination='generic/platform=macOS'
    fi
    archive="$out/$platform.xcarchive"
    xcodebuild -project "$project" -scheme "$target" -configuration Release \
        -destination "$destination" -derivedDataPath "$RUNNER_TEMP/derived-$platform" \
        -archivePath "$archive" CURRENT_PROJECT_VERSION="$build" CODE_SIGNING_ALLOWED=NO archive
    app="$archive/Products/Applications/$target.app"
    if [[ $platform = mac ]]; then
        lipo -verify_arch arm64 x86_64 "$app/Contents/MacOS/$target"
        # Embed only sandbox + outbound client entitlements before cloud export.
        codesign --force --sign - --options runtime --timestamp=none \
            --entitlements mobile/ios/Mac/Console.entitlements "$app"
        codesign --verify --strict "$app"
    else
        lipo -verify_arch arm64 "$app/$target"
    fi
    python3 -I mobile/ios/archive.py verify "$archive" "$platform" "$build"
done
printf '%s\n' "$GITHUB_SHA" > "$out/SOURCE_SHA"
(cd "$out" && zip -qry console.zip ios.xcarchive mac.xcarchive SOURCE_SHA)
echo "Validated Mac, iPhone and iPad build $build for $GITHUB_SHA" >> "$GITHUB_STEP_SUMMARY"
