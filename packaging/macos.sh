#!/bin/sh
# Builds the .app (with SCENE_PACK and SCENE_KEY set: with that scene inside)
# Result: dist/DesktopSnowglobe-macOS.zip for Intel and Apple silicon. Run it on a Mac from the project folder.
set -eu
APP="dist/Desktop Snowglobe.app"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=12.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
rm -rf dist && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/desktop-snowglobe" target/aarch64-apple-darwin/release/desktop-snowglobe target/x86_64-apple-darwin/release/desktop-snowglobe
SET=dist/icon.iconset && mkdir -p "$SET"
for s in 16 32 128 256; do
  sips -z $s $s assets/icon.png --out "$SET/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) assets/icon.png --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$SET" -o "$APP/Contents/Resources/icon.icns" && rm -rf "$SET"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.desktop-snowglobe</string>
<key>CFBundleName</key><string>Desktop Snowglobe</string>
<key>CFBundleExecutable</key><string>desktop-snowglobe</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
# signed without a certificate: macOS asks once, then "Open Anyway" works
cp LICENSE ART-LICENSE.md THIRD-PARTY.md THIRD-PARTY-LICENSES.txt "$APP/Contents/Resources/"
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"
(cd dist && ditto -c -k --keepParent "Desktop Snowglobe.app" DesktopSnowglobe-macOS.zip)
ls -l dist
