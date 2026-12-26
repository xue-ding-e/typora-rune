#!/usr/bin/env bash
# Build, bundle, ad-hoc sign and optionally install Typora Rune for macOS.
#
# Usage:
#   scripts/package-macos.sh                 # build + bundle into dist/
#   scripts/package-macos.sh --skip-build    # reuse target/release/typora-rune
#   scripts/package-macos.sh --install       # also replace /Applications/Typora Rune.app
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

INSTALL=0
SKIP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --install) INSTALL=1 ;;
    --skip-build) SKIP_BUILD=1 ;;
    -h|--help)
      sed -n '2,8p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *)
      echo "unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "package-macos.sh must run on macOS" >&2
  exit 1
fi

ARCH="$(uname -m)"
case "$ARCH" in
  arm64|x86_64) ;;
  *)
    echo "unsupported macOS architecture: $ARCH" >&2
    exit 1
    ;;
esac

if [[ "$SKIP_BUILD" -eq 0 ]]; then
  echo "Building Typora Rune (release)..."
  cargo build --release --locked
fi

EXE="$ROOT/target/release/typora-rune"
if [[ ! -x "$EXE" ]]; then
  echo "release executable not found: $EXE" >&2
  exit 1
fi

BUILD_LABEL="$(sed -n 's/.*pub const BUILD_LABEL: &str = "\(v[0-9][0-9]*\)".*/\1/p' src/main.rs | head -n 1)"
if [[ -z "$BUILD_LABEL" ]]; then
  echo "could not read BUILD_LABEL from src/main.rs" >&2
  exit 1
fi
BUILD_NUMBER="${BUILD_LABEL#v}"
SHORT_VERSION="0.${BUILD_NUMBER}.0"

APP_NAME="Typora Rune.app"
SUFFIX="${BUILD_LABEL}-macos-${ARCH}"
DIST_ROOT="$ROOT/dist"
DIST_DIR="$DIST_ROOT/typora-rune-${SUFFIX}"
DIST_APP="$DIST_DIR/$APP_NAME"

if [[ -d "$DIST_APP" ]] && pgrep -f "$DIST_APP/Contents/MacOS/typora-rune" >/dev/null 2>&1; then
  echo "Typora Rune is running from $DIST_APP; quit it before packaging" >&2
  exit 1
fi

rm -rf "$DIST_APP"
mkdir -p "$DIST_APP/Contents/MacOS" "$DIST_APP/Contents/Resources"

install -m 755 "$EXE" "$DIST_APP/Contents/MacOS/typora-rune"
cp -R fixtures "$DIST_APP/Contents/Resources/fixtures"
cp README.md CHANGELOG.md THIRD_PARTY_NOTICES.md assets/unicode/UNICODE-LICENSE.txt "$DIST_APP/Contents/Resources/"
cp -R docs "$DIST_APP/Contents/Resources/docs"
cp assets/logo/app.icns "$DIST_APP/Contents/Resources/AppIcon.icns"


# Finder metadata on bundled assets makes codesign reject the bundle.
xattr -cr "$DIST_APP" 2>/dev/null || true
cat > "$DIST_APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>Typora Rune</string>
    <key>CFBundleName</key>
    <string>Typora Rune</string>
    <key>CFBundleExecutable</key>
    <string>typora-rune</string>
    <key>CFBundleIdentifier</key>
    <string>com.xuedinge.typora-rune</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${SHORT_VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${BUILD_NUMBER}</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>Typora Rune contributors</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.productivity</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>md</string>
                <string>markdown</string>
                <string>mdown</string>
                <string>mkdn</string>
            </array>
            <key>CFBundleTypeName</key>
            <string>Markdown document</string>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
            <key>LSHandlerRank</key>
            <string>Owner</string>
        </dict>
    </array>
</dict>
</plist>
PLIST

plutil -lint "$DIST_APP/Contents/Info.plist" >/dev/null
codesign --force --sign - "$DIST_APP" >/dev/null
codesign --verify --deep --strict "$DIST_APP"

VERSION_OUTPUT="$("$DIST_APP/Contents/MacOS/typora-rune" --version)"
EXPECTED="Typora Rune ${BUILD_LABEL}"
if [[ "$VERSION_OUTPUT" != "$EXPECTED" ]]; then
  echo "version mismatch: got '$VERSION_OUTPUT', expected '$EXPECTED'" >&2
  exit 1
fi

echo "Bundle : $DIST_APP"
echo "Version: $VERSION_OUTPUT ($(du -sh "$DIST_APP" | awk '{print $1}'))"

if [[ "$INSTALL" -eq 1 ]]; then
  DEST="/Applications/$APP_NAME"
  if pgrep -f "$DEST/Contents/MacOS/typora-rune" >/dev/null 2>&1; then
    echo "Typora Rune is running from $DEST; quit it (Cmd+Q) before installing" >&2
    exit 1
  fi
  rm -rf "$DEST"
  ditto "$DIST_APP" "$DEST"
  codesign --verify --deep --strict "$DEST"
  xattr -dr com.apple.quarantine "$DEST" 2>/dev/null || true
  echo "Installed: $DEST"
fi
