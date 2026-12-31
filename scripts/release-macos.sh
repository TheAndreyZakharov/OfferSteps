#!/bin/bash
# Produce a verified, local macOS release from clean, committed sources.
set -euo pipefail

fail() { printf 'Release: %s\n' "$*" >&2; exit 1; }
[[ $# == 0 ]] || fail "Use npm run release:macos (no arguments)."
[[ "$(uname -s)" == Darwin ]] || fail "This command requires macOS."
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
[[ -z "$(git status --porcelain)" ]] || fail "Commit source changes before building."
commit="$(git rev-parse --verify HEAD)"
arch="$(uname -m)"
case "$arch" in arm64) tauri_arch=aarch64 ;; x86_64) tauri_arch=x64 ;; *) fail "Unsupported Mac architecture: $arch" ;; esac
version="$(node -p 'require("./package.json").version')"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][A-Za-z0-9.-]+)?$ ]] || fail "Invalid package version."

release="$PWD/releases"
builds="$release/builds"
latest="$release/latest-macos"
lock="$release/.publish.lock"
for dir in "$release" "$builds"; do
  [[ ! -L "$dir" ]] || fail "Refusing symlinked release directory."
  mkdir -p "$dir"
done
# Atomically replace only our own generated link, never a user directory.
if [[ -L "$latest" ]]; then
  case "$(readlink "$latest")" in builds/OfferSteps-*) ;; *) fail "Unexpected latest link; leaving it untouched." ;; esac
elif [[ -e "$latest" ]]; then
  fail "The latest path is not a release link; leaving it untouched."
fi
umask 077
mkdir "$lock" || fail "Another release may be running (.publish.lock)."
stage=''
mount=''
cleanup() {
  if [[ -n "$mount" ]]; then
    if ! hdiutil detach "$mount" >/dev/null 2>&1; then
      printf 'Could not detach this release verification image: %s\n' "$mount" >&2
      # Do not remove a mount point or its contents.
      rmdir "$lock" 2>/dev/null || true
      return
    fi
  fi
  [[ -z "$stage" ]] || rm -rf -- "$stage"
  [[ ! -L "$lock/latest" ]] || rm "$lock/latest"
  rmdir "$lock" 2>/dev/null || true
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
stage="$(mktemp -d "$builds/.staging.XXXXXXXX")"
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
base="OfferSteps-${version}-macOS-${arch}-${commit:0:12}"
generation="$base-$stamp-${stage##*.}"

# No inherited QA configuration or alternate Cargo target output.
unset TAURI_CONFIG TAURI_BUNDLER_DMG_IGNORE_CI CARGO_TARGET_DIR CARGO_BUILD_TARGET
(umask 022; CI=true npm run tauri -- build --ci --bundles app,dmg -- --locked)
[[ "$(git rev-parse HEAD)" == "$commit" && -z "$(git status --porcelain)" ]] ||
  fail "Sources changed during the release build."
app="$PWD/src-tauri/target/release/bundle/macos/OfferSteps.app"
dmg="$PWD/src-tauri/target/release/bundle/dmg/OfferSteps_${version}_${tauri_arch}.dmg"
executable="OfferSteps.app/Contents/MacOS/offersteps"
[[ -d "$app" && -f "$dmg" ]] || fail "The expected native bundles were not produced."
verify_app() {
  local bundle="$1"
  [[ "$(plutil -extract CFBundleIdentifier raw -o - "$bundle/Contents/Info.plist")" == com.theandreyzakharov.offersteps ]] ||
    fail "Not a production OfferSteps bundle."
  [[ "$(plutil -extract CFBundleShortVersionString raw -o - "$bundle/Contents/Info.plist")" == "$version" ]] ||
    fail "App and package versions differ."
  [[ "$(lipo -archs "$bundle/Contents/MacOS/offersteps")" == "$arch" ]] ||
    fail "App architecture does not match this Mac."
  codesign --verify --deep --strict "$bundle"
  codesign --display --verbose=4 "$bundle" 2>&1 | grep -x 'Signature=adhoc' >/dev/null ||
    fail "Expected the configured ad hoc signing."
}
verify_app "$app"
hdiutil verify "$dmg"
printf 'Creating %s.zip\n' "$base"
ditto -c -k --sequesterRsrc --keepParent "$app" "$stage/$base.zip"
cp "$dmg" "$stage/$base.dmg"
(cd "$(dirname "$app")" && shasum -a 256 "$executable") > "$stage/APP_EXECUTABLE_SHA256.txt"
# Check the distributable ZIP (including extraction and the original signature).
unzip -tq "$stage/$base.zip"
mkdir "$stage/extracted"
ditto -x -k "$stage/$base.zip" "$stage/extracted"
verify_app "$stage/extracted/OfferSteps.app"
(cd "$stage/extracted" && shasum -a 256 -c ../APP_EXECUTABLE_SHA256.txt)
# Check the actual copy of the disk image, offline and read-only.
mkdir "$stage/image"
hdiutil verify "$stage/$base.dmg"
mount="$stage/image"
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mount" "$stage/$base.dmg" >/dev/null
verify_app "$mount/OfferSteps.app"
[[ "$(readlink "$mount/Applications")" == /Applications ]] || fail "Missing Applications link."
[[ "$(find "$mount" -maxdepth 1 -type d -name '*.app' | wc -l | tr -d ' ')" == 1 ]] ||
  fail "Unexpected additional application in disk image."
(cd "$mount" && shasum -a 256 -c "$stage/APP_EXECUTABLE_SHA256.txt")
hdiutil detach "$mount" >/dev/null
mount=''
rmdir "$stage/image"
rm -rf -- "$stage/extracted"
(cd "$stage" && shasum -a 256 "$base.zip" "$base.dmg" > SHA256SUMS.txt && shasum -a 256 -c SHA256SUMS.txt)
cat > "$stage/RELEASE.txt" <<META
OfferSteps $version
Platform: macOS
Architecture: $arch
Source commit: $commit
Packaged UTC: $stamp
App signing: ad hoc (not notarized)
ZIP and DMG: SHA256SUMS.txt
Extracted application executable: APP_EXECUTABLE_SHA256.txt
META
[[ "$(git rev-parse HEAD)" == "$commit" && -z "$(git status --porcelain)" ]] ||
  fail "Sources changed while verifying the release."
# Rename within one filesystem, then atomically swap the latest symlink.
# All completed generations are retained; an interrupted build leaves latest alone.
[[ ! -e "$builds/$generation" && ! -L "$builds/$generation" ]] || fail "Release generation already exists."
if [[ -L "$latest" ]]; then
  case "$(readlink "$latest")" in builds/OfferSteps-*) ;; *) fail "Latest changed; leaving it untouched." ;; esac
elif [[ -e "$latest" ]]; then
  fail "Latest became a non-link; leaving it untouched."
fi
mv -h "$stage" "$builds/$generation"
stage=''
ln -s "builds/$generation" "$lock/latest"
mv -fh "$lock/latest" "$latest"
printf '\nLatest verified release: %s\n' "$latest"
(cd "$latest" && cat RELEASE.txt SHA256SUMS.txt APP_EXECUTABLE_SHA256.txt)
