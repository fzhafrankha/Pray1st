#!/bin/sh
# Builds target/desktop/Pray1st.app (debug or release) from crates/desktop and signs it
# ad hoc, or with the identity in PRAY1ST_SIGN_ID. Usage: bundle.sh <debug|release>
set -eu
MODE=${1:-debug}
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$ROOT"
case "$MODE" in
  debug) cargo build -p pray1st-desktop; BIN=target/debug/pray1st-desktop ;;
  release) cargo build -p pray1st-desktop --release; BIN=target/release/pray1st-desktop ;;
  *) echo "usage: $0 <debug|release>" >&2; exit 2 ;;
esac
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/desktop/Cargo.toml | head -1)
APP=target/desktop/Pray1st.app
# Rebuilt from scratch each time (build output only).
rm -r -f "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/pray1st-desktop"
sed "s/@VERSION@/$VERSION/g" crates/desktop/macos/Info.plist > "$APP/Contents/Info.plist"
cp -R crates/desktop/macos/en.lproj crates/desktop/macos/id.lproj "$APP/Contents/Resources/"
codesign --force --sign "${PRAY1ST_SIGN_ID:--}" --timestamp=none "$APP"
echo "$APP"
