#!/bin/sh
set -eu

cd "$(dirname "$0")/../.."
case "$(uname -s):$(uname -m)" in
    Darwin:arm64) target=aarch64-apple-darwin; arch=arm64 ;;
    Darwin:x86_64) target=x86_64-apple-darwin; arch=amd64 ;;
    *) printf '%s\n' 'Run this script on macOS with the Xcode Command Line Tools installed.' >&2; exit 1 ;;
esac

signing_identity=${MOCON_MACOS_SIGNING_IDENTITY:--}
notary_profile=${MOCON_MACOS_NOTARY_PROFILE:-}
if [ "$signing_identity" = - ] && [ -n "$notary_profile" ]; then
    printf '%s\n' 'Set MOCON_MACOS_SIGNING_IDENTITY to a Developer ID Application identity for notarization.' >&2
    exit 1
fi

package=$(cargo pkgid --locked -p mocon)
version=${package##*#}
version=${version##*@}
target_dir=${CARGO_TARGET_DIR:-"$PWD/target"}
cargo build --locked --profile dist --target "$target" --target-dir "$target_dir" -p mocon --bin mocon

output="$target_dir/installer"
mkdir -p "$output"
stage=$(mktemp -d "$output/.mocon.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
image="$stage/image"
app="$image/Mocon.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$target_dir/$target/dist/mocon" "$app/Contents/MacOS/mocon"
install -m 644 crates/mocon/assets/Info.plist "$app/Contents/Info.plist"
install -m 644 installer/macos/mocon.icns "$app/Contents/Resources/mocon.icns"
install -m 644 LICENSE "$app/Contents/Resources/LICENSE.txt"
install -m 644 installer/macos/EULA.txt "$image/EULA.txt"
plutil -insert CFBundleShortVersionString -string "${version%%[-+]*}" "$app/Contents/Info.plist"
plutil -insert CFBundleIconFile -string mocon.icns "$app/Contents/Info.plist"
ln -s /Applications "$image/Applications"

if [ "$signing_identity" = - ]; then
    # ponytail: Use a local signature for test builds.
    codesign --force --sign - "$app"
else
    codesign --force --sign "$signing_identity" --timestamp --options runtime \
        --entitlements installer/macos/entitlements.plist "$app"
fi
codesign --verify --strict "$app"
MOCON_HOME="$stage/data" "$app/Contents/MacOS/mocon" --plugins help >/dev/null

filename="Mocon-$version-macos-$arch.dmg"
dmg="$stage/$filename"
hdiutil create -volname Mocon -srcfolder "$image" -format UDZO "$dmg"
if [ "$signing_identity" != - ]; then
    codesign --force --sign "$signing_identity" --timestamp "$dmg"
    codesign --verify --strict "$dmg"
fi
if [ -n "$notary_profile" ]; then
    receipt="$stage/notary.json"
    if ! xcrun notarytool submit "$dmg" --keychain-profile "$notary_profile" --wait --output-format json > "$receipt"; then
        cat "$receipt" >&2
        exit 1
    fi
    status=$(plutil -extract status raw -o - "$receipt")
    if [ "$status" != Accepted ]; then
        cat "$receipt" >&2
        exit 1
    fi
    xcrun stapler staple "$dmg"
    xcrun stapler validate "$dmg"
fi
hdiutil verify "$dmg"
mv -f "$dmg" "$output/$filename"
printf '%s\n' "$output/$filename"
