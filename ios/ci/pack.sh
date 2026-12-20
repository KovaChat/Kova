#!/bin/sh
set -eu
out=$1
app=$2
plist() { /usr/libexec/PlistBuddy -c "$2" "$1"; }
rm -rf "$app"
mkdir -p "$app"
cp "$out/Kova-App" "$app/Kova"
cp Info.plist "$app/Info.plist"
plutil -convert xml1 "$app/Info.plist"
for entry in "CFBundleIdentifier string dev.alessiodam.kova" "CFBundleExecutable string Kova" \
    "CFBundleName string Kova" "CFBundlePackageType string APPL" "CFBundleVersion string 1" \
    "CFBundleShortVersionString string 1.0" "MinimumOSVersion string 18.0" \
    "CFBundleSupportedPlatforms array" "UIDeviceFamily array" "CFBundleInfoDictionaryVersion string 6.0" \
    "CFBundleDevelopmentRegion string en" "LSRequiresIPhoneOS bool true"; do
    set -- $entry
    plist "$app/Info.plist" "Add :$1 $2 ${3:-}"
done
plist "$app/Info.plist" "Add :CFBundleSupportedPlatforms:0 string iPhoneSimulator"
plist "$app/Info.plist" "Add :UIDeviceFamily:0 integer 1"
plist "$app/Info.plist" "Add :UIDeviceFamily:1 integer 2"
cp .resources/*.ttf .resources/Wordmark.png .resources/PrivacyInfo.xcprivacy "$app/"
widget=$(find "$out" -maxdepth 1 -type f -perm -u+x -name 'KovaWidget*' | head -1)
if [ -n "$widget" ]; then
    appex="$app/PlugIns/KovaWidget.appex"
    mkdir -p "$appex"
    cp "$widget" "$appex/KovaWidget"
    cp KovaWidget-Info.plist "$appex/Info.plist"
    plist "$appex/Info.plist" "Add :CFBundleIdentifier string dev.alessiodam.kova.KovaWidget"
    plist "$appex/Info.plist" "Add :CFBundleExecutable string KovaWidget"
    plist "$appex/Info.plist" "Add :CFBundleName string KovaWidget"
    plist "$appex/Info.plist" "Add :CFBundleInfoDictionaryVersion string 6.0"
    plist "$appex/Info.plist" "Add :CFBundleDevelopmentRegion string en"
    plist "$appex/Info.plist" "Add :CFBundleSupportedPlatforms array"
    plist "$appex/Info.plist" "Add :CFBundleSupportedPlatforms:0 string iPhoneSimulator"
    plist "$appex/Info.plist" "Add :CFBundlePackageType string XPC!"
    plist "$appex/Info.plist" "Add :CFBundleVersion string 1"
    plist "$appex/Info.plist" "Add :CFBundleShortVersionString string 1.0"
    plist "$appex/Info.plist" "Add :MinimumOSVersion string 18.0"
fi
codesign --force --sign - --deep "$app"
ls -la "$app"
