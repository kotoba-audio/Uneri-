#!/usr/bin/env bash
# Compile l'application et les plugins, puis construit le DMG et l'archive macOS dans dist/.
# Prérequis : dmgbuild (pip install dmgbuild==1.6.5).
# Utilisé par la CI ; fonctionne aussi en local : bash scripts/package-macos.sh
#   ARCHS="aarch64-apple-darwin"  pour ne compiler que pour son Mac (par défaut : universel).
set -euo pipefail
cd "$(dirname "$0")/.."
# Même version minimale que LSMinimumSystemVersion ci-dessous.
export MACOSX_DEPLOYMENT_TARGET=11.0
read -ra archs <<< "${ARCHS:-aarch64-apple-darwin x86_64-apple-darwin}"
target="${CARGO_TARGET_DIR:-target}"
pkgid=$(cargo pkgid -p kotoba-uneri-app)
version="${pkgid##*[@#]}"

bins=()
for a in "${archs[@]}"; do
  cargo build -p kotoba-uneri-app --release --locked --target "$a"
  bins+=("$target/$a/release/kotoba-uneri")
done
if [ "${#archs[@]}" -gt 1 ]; then
  suffix=universal
  cargo xtask bundle-universal kotoba-uneri --release --locked
else
  suffix="${archs[0]%%-*}"
  cargo xtask bundle kotoba-uneri --release --locked --target "${archs[0]}"
fi

name="KotobaUneri-$version-macos-$suffix"
stage="$target/package/$name"
app="$stage/Kotoba Uneri.app"
rm -rf dist "$stage"
mkdir -p dist "$app/Contents/MacOS" "$app/Contents/Resources" "$stage/Plugins"
lipo -create "${bins[@]}" -output "$app/Contents/MacOS/kotoba-uneri"

iconset="$target/package/icon.iconset"
rm -rf "$iconset"; mkdir -p "$iconset"
for s in 16 32 128 256; do
  sips -z $s $s assets/icon-256.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/icon.icns"

# Sans NSMicrophoneUsageDescription, macOS refuse l'accès à l'entrée audio.
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Kotoba Uneri</string>
  <key>CFBundleIdentifier</key><string>io.github.kotoba-audio.uneri</string>
  <key>CFBundleExecutable</key><string>kotoba-uneri</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Kotoba Uneri a besoin de l'entrée audio pour traiter le son de ton instrument.</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

cp -R "$target/bundled/Kotoba Uneri.vst3" "$target/bundled/Kotoba Uneri.clap" "$stage/Plugins/"
cp LICENSE "$stage/LICENSE.txt"
cat > "$stage/LISEZMOI.txt" <<TXT
Kotoba Uneri $version - simulateur d'ampli open source (GPL-3.0)
https://github.com/kotoba-audio/Uneri-

APPLICATION
  Glisser Kotoba Uneri.app dans Applications, puis l'ouvrir.
  Application non signée par Apple : au premier lancement, aller dans
  Réglages Système > Confidentialité et sécurité > « Ouvrir quand même ».
  Accepter l'accès au micro : c'est l'entrée de la carte son.

PLUGINS (DAW)
  VST3 : copier Plugins/Kotoba Uneri.vst3 dans ~/Library/Audio/Plug-Ins/VST3/
  CLAP : copier Plugins/Kotoba Uneri.clap dans ~/Library/Audio/Plug-Ins/CLAP/
  Si le DAW les refuse, lancer dans le Terminal :
    xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/"Kotoba Uneri.vst3"
    xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/CLAP/"Kotoba Uneri.clap"
TXT

# Signature locale (sans compte Apple) : obligatoire sur les Mac Apple Silicon.
for b in "$app" "$stage"/Plugins/*; do
  codesign --force --deep --sign - "$b"
  codesign --verify --deep --strict "$b"
done

ditto -c -k --keepParent "$stage" "dist/$name.zip"
# DMG d'installation : l'application à glisser dans Applications (fond net en Retina).
bg="$target/package/dmg-background"
sips -s format png -s dpiWidth 144 -s dpiHeight 144 assets/dmg-background@2x.jpg --out "$bg@2x.png" >/dev/null
sips -s format png -s dpiWidth 72 -s dpiHeight 72 -z 420 660 assets/dmg-background@2x.jpg --out "$bg.png" >/dev/null
tiffutil -cathidpicheck "$bg.png" "$bg@2x.png" -out "$bg.tiff"
dmgbuild -s scripts/dmg-settings.py -D app="$app" -D background="$bg.tiff" \
  -D icon="$app/Contents/Resources/icon.icns" "Kotoba Uneri" "dist/$name.dmg"
hdiutil verify -quiet "dist/$name.dmg"

(cd dist && shasum -a 256 ./*.dmg ./*.zip | sed 's|\./||' > SHA256SUMS-macos.txt)
ls -l dist
