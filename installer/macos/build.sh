#!/bin/sh
# macOS 앱 묶음 만들기: dist/Inkboard.app 과 dist/Inkboard_macOS_<버전>.zip
# 사용: installer/macos/build.sh [--universal]
set -eu
export MACOSX_DEPLOYMENT_TARGET=14.0
cd "$(dirname "$0")/../.."
VER=$(tr -d '\r' < Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
if [ "${1:-}" = "--universal" ]; then
  cargo build --release --locked --target aarch64-apple-darwin
  cargo build --release --locked --target x86_64-apple-darwin
  BIN=target/inkboard-universal
  lipo -create -output "$BIN" target/aarch64-apple-darwin/release/inkboard target/x86_64-apple-darwin/release/inkboard
else
  cargo build --release --locked
  BIN=target/release/inkboard
fi
APP=dist/Inkboard.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/Inkboard"
cp assets/macos/Inkboard.icns "$APP/Contents/Resources/"
cat LICENSE installer/THIRD_PARTY_LICENSES.txt assets/fonts/LICENSE.md > "$APP/Contents/Resources/THIRD_PARTY_LICENSES.txt"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Inkboard</string>
  <key>CFBundleDisplayName</key><string>Inkboard</string>
  <key>CFBundleIdentifier</key><string>io.github.baem1n.inkboard</string>
  <key>CFBundleExecutable</key><string>Inkboard</string>
  <key>CFBundleIconFile</key><string>Inkboard</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VER</string>
  <key>CFBundleVersion</key><string>$VER</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict>
</plist>
PLIST
# 이 Mac의 "Inkboard Local" 인증서(make-cert.sh)가 있으면 그것으로, 없으면 임시 서명(ad-hoc).
# 같은 인증서로 서명해야 다시 빌드해도 화면 기록·손쉬운 사용 권한이 유지된다.
ID=$(security find-identity -p codesigning 2>/dev/null | awk '/"Inkboard Local"/ {print $2; exit}')
if [ -n "$ID" ] && codesign --force --sign "$ID" "$APP" 2>/dev/null; then
  echo "서명: Inkboard Local"
else
  echo "서명: 임시(ad-hoc) — 빌드마다 macOS 권한을 다시 허용해야 합니다 (installer/macos/make-cert.sh 참고)"
  codesign --force --sign - "$APP"
fi
(cd dist && rm -f "Inkboard_macOS_$VER.zip" && ditto -c -k --keepParent Inkboard.app "Inkboard_macOS_$VER.zip")
echo "$APP"
echo "dist/Inkboard_macOS_$VER.zip"
