#!/usr/bin/env bash
# Installs Voice into your own ~/Applications folder.
# Clears quarantine on the installed copy because it is ad-hoc signed, not by Apple yet (PB-D3).
set -euo pipefail

no_open=false
case "$#:${1-}" in
  0:) ;;
  1:--no-open) no_open=true ;;
  *) echo 'Usage: bash install.sh [--no-open]' >&2; exit 2 ;;
esac

fail() { echo "$*" >&2; exit 1; }
[ "$(uname -s)" = Darwin ] || fail "Voice's installer is for Macs only."
[ "$EUID" != 0 ] || fail 'Please run this without sudo. Voice installs into your own Applications folder and needs no password.'

here="$(cd "$(dirname "$0")" && pwd)"
source_app="$here/Voice.app"
if [ ! -d "$source_app" ] || [ -L "$source_app" ]; then
  fail "Voice.app isn't next to this installer. Unzip the file you were sent again and run install.sh from the folder it makes."
fi
damaged='This copy of Voice looks damaged. Ask for a new copy.'
# --strict also refuses a symlink that leaves the bundle, which keeps xattr -dr below inside the copy, so this check stays first.
codesign --verify --deep --strict "$source_app" >/dev/null 2>&1 || fail "$damaged"

executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$source_app/Contents/Info.plist" 2>/dev/null) || fail "$damaged"
architectures=$(lipo -archs "$source_app/Contents/MacOS/$executable" 2>/dev/null) || fail "$damaged"
if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
  mac_arch=arm64
  this_mac='an Apple chip'
else
  mac_arch=x86_64
  this_mac='an Intel chip'
fi
read -r -a arch_list <<< "$architectures"
compatible=false
made_for=''
for arch in "${arch_list[@]}"; do
  if [ "$arch" = "$mac_arch" ] || { [ "$mac_arch" = arm64 ] && [ "$arch" = arm64e ]; }; then
    compatible=true
  fi
  case "$arch" in
    arm64|arm64e) chip='Apple chip' ;;
    x86_64) chip='Intel chip' ;;
    *) chip="$arch" ;;
  esac
  made_for="${made_for:+$made_for and }$chip"
done
"$compatible" || fail "This copy is made for $made_for Macs, and this Mac has $this_mac. Ask for a copy made for this Mac."

# Each command the app ships (voice, and the Radio it carries) is a regular executable file for this Mac.
bundled() {
  local binary="$source_app/Contents/MacOS/$1" architectures arch
  local -a binary_arch_list
  [ -f "$binary" ] && [ ! -L "$binary" ] && [ -x "$binary" ] || return 1
  architectures=$(lipo -archs "$binary" 2>/dev/null) || return 1
  read -r -a binary_arch_list <<< "$architectures"
  for arch in "${binary_arch_list[@]}"; do
    if [ "$arch" = "$mac_arch" ] || { [ "$mac_arch" = arm64 ] && [ "$arch" = arm64e ]; }; then
      return 0
    fi
  done
  return 1
}
bundled voice || fail "$damaged"
bundled radio || fail "$damaged"

mkdir -p "$HOME/Applications"
staging=$(mktemp -d "$HOME/Applications/.voice-install.XXXXXX")
trap 'rm -rf "$staging"' EXIT
copy="$staging/Voice.app"
ditto "$source_app" "$copy"
not_ready="Voice couldn't be made ready to open. Nothing was installed."
if ! quarantine_error=$(xattr -dr com.apple.quarantine "$copy" 2>&1); then
  case "$quarantine_error" in
    *'No such xattr'*|*'No such attribute'*) ;;
    *) fail "$not_ready" ;;
  esac
fi
attributes=$(xattr -lr "$copy" 2>/dev/null) || fail "$not_ready"
[[ "$attributes" != *com.apple.quarantine* ]] || fail "$not_ready"
codesign --verify --deep --strict "$copy" >/dev/null 2>&1 || fail "$damaged"

installed="$HOME/Applications/Voice.app"
identifier=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$copy/Contents/Info.plist" 2>/dev/null) || fail "$damaged"
if [ -e "$installed" ] || [ -L "$installed" ]; then
  collision="There's already an app called Voice in your Applications folder, and it isn't this one. Move it somewhere else, then run the installer again."
  installed_identifier=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$installed/Contents/Info.plist" 2>/dev/null) || fail "$collision"
  [ "$installed_identifier" = "$identifier" ] || fail "$collision"
fi
rm -rf "$installed"
mv "$copy" "$installed"
echo "Voice is installed in your Applications folder: $installed"
# Radio, which links your computers, is installed by the installed copy's own voice, so the handler
# Radio records is the one that lasts. Voice works without Radio: its failure never fails this install.
echo 'Setting up Radio, which links your computers. This can take a minute.'
if ! "$installed/Contents/MacOS/voice" radio install; then
  echo 'Voice is installed and works without Radio. It will try to install Radio again each time you open it.' >&2
fi
# Lets other apps list Voice's background services. Voice works without it: its failure never fails this install.
if ! "$installed/Contents/MacOS/voice" services install; then
  echo "Voice is installed. To let other apps list its background services, run: $installed/Contents/MacOS/voice services install" >&2
fi
if ! "$no_open"; then
  open "$installed"
fi
