#!/bin/sh
# Builds ned.app in target/, as a release build. Run it from the project root.
set -e
cargo build --release -p ned
app=target/ned.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/ned "$app/Contents/MacOS/ned"
cp -R sample-world "$app/Contents/Resources/sample-world"
cp assets/ned.icns "$app/Contents/Resources/ned.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>ned</string>
  <key>CFBundleIdentifier</key><string>dev.ned.app</string>
  <key>CFBundleExecutable</key><string>ned</string>
  <key>CFBundleIconFile</key><string>ned</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$app" >/dev/null 2>&1
echo "$app"
