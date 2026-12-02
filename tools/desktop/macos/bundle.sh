#!/bin/sh
# Builds target/desktop/Pray1st.app from crates/desktop and signs it.
#   debug:   host architecture, debug build.
#   release: universal (arm64 + x86_64) release build, then dist/Pray1st-<version>-macos-universal
#            .zip and .dmg (installer window laid out by dmgbuild, tools/desktop/macos/dmg/).
# Signing identity: $PRAY1ST_SIGN_ID, else "Pray1st Code Signing" when it is in the keychain
# (tools/desktop/macos/make-sign-id.sh), else ad hoc ("-", e.g. CI). Not notarized: Gatekeeper
# blocks a downloaded copy until right-click › Open (or `xattr -dr com.apple.quarantine`).
# Usage: bundle.sh <debug|release>
set -eu
MODE=${1:-debug}
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$ROOT"
OUT=target/desktop
APP=$OUT/Pray1st.app
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/desktop/Cargo.toml | head -1)
case "$MODE" in
  debug)
    cargo build -p pray1st-desktop
    BIN=target/debug/pray1st-desktop ;;
  release)
    rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
    for T in aarch64-apple-darwin x86_64-apple-darwin; do
      cargo build -p pray1st-desktop --release --target "$T"
    done
    mkdir -p "$OUT"
    BIN=$OUT/pray1st-desktop-universal
    lipo -create -output "$BIN" \
      target/aarch64-apple-darwin/release/pray1st-desktop \
      target/x86_64-apple-darwin/release/pray1st-desktop ;;
  *) echo "usage: $0 <debug|release>" >&2; exit 2 ;;
esac
if [ -z "${PRAY1ST_SIGN_ID:-}" ]; then
  if security find-identity -p codesigning 2>/dev/null | grep -q '"Pray1st Code Signing"'; then
    PRAY1ST_SIGN_ID="Pray1st Code Signing"
  else
    PRAY1ST_SIGN_ID=-
  fi
fi

# Rebuilt from scratch each time (build output only).
rm -r -f "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/pray1st-desktop"
sed "s/@VERSION@/$VERSION/g" crates/desktop/macos/Info.plist > "$APP/Contents/Info.plist"
cp -R crates/desktop/macos/en.lproj crates/desktop/macos/id.lproj "$APP/Contents/Resources/"

# AppIcon.icns from the 1024 px icon (Figma 12:20, crates/desktop/assets/icon.svg).
SET=$OUT/AppIcon.iconset
rm -r -f "$SET" && mkdir -p "$SET"
for S in 16 32 128 256 512; do
  sips -z $S $S crates/desktop/assets/icon-1024.png --out "$SET/icon_${S}x${S}.png" >/dev/null
  D=$((S * 2))
  sips -z $D $D crates/desktop/assets/icon-1024.png --out "$SET/icon_${S}x${S}@2x.png" >/dev/null
done
iconutil -c icns "$SET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -r -f "$SET"

codesign --force --options runtime --timestamp=none --sign "$PRAY1ST_SIGN_ID" "$APP"
echo "signed: $PRAY1ST_SIGN_ID"

if [ "$MODE" = release ]; then
  rm -f "$BIN"
  mkdir -p dist
  NAME=Pray1st-$VERSION-macos-universal
  rm -f "dist/$NAME.zip" "dist/$NAME.dmg"
  ditto -c -k --keepParent "$APP" "dist/$NAME.zip"
  # Installer window (Figma 26:97): dmgbuild writes the window layout into .DS_Store directly,
  # no Finder scripting. Background: tools/desktop/macos/dmg/make-background.py.
  DMG=tools/desktop/macos/dmg
  VENV=$OUT/dmgbuild-venv
  [ -x "$VENV/bin/dmgbuild" ] || { python3 -m venv "$VENV" && "$VENV/bin/pip" -q --disable-pip-version-check install dmgbuild==2.0.0; }
  tiffutil -cathidpicheck "$DMG/background.png" "$DMG/background@2x.png" -out "$OUT/background.tiff" >/dev/null 2>&1
  "$VENV/bin/dmgbuild" -s "$DMG/settings.py" -D app="$APP" -D background="$OUT/background.tiff" \
    -D icon="$APP/Contents/Resources/AppIcon.icns" Pray1st "dist/$NAME.dmg" >/dev/null
  rm -f "$OUT/background.tiff"
  ls -l dist/
fi
echo "$APP"
