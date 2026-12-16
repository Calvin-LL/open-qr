#!/usr/bin/env bash
# Runs MlKitScan on the connected device or emulator and writes its results.
#
#   ./run.sh <frames> <output.json> [repeats]
set -euo pipefail

frames="$(cd "$1" && pwd)"
output="$2"
repeats="${3:-3}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
package=sh.calvin.openqr.benchmark

"$here/gradlew" -p "$here" -Pframes="$frames" assembleDebug assembleDebugAndroidTest
adb install -r "$here/build/outputs/apk/debug/mlkit-scan-debug.apk"
adb install -r "$here/build/outputs/apk/androidTest/debug/mlkit-scan-debug-androidTest.apk"
adb shell am instrument -w -e repeats "$repeats" \
    "$package.test/androidx.test.runner.AndroidJUnitRunner"
adb exec-out run-as "$package" cat files/mlkit.json > "$output"
adb uninstall "$package.test" > /dev/null
adb uninstall "$package" > /dev/null
