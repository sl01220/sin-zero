#!/bin/sh
# Builds out/sin-zero_<version>_arm64.deb, the one for the store.
set -eu
cd "$(dirname "$0")"
pkg=sin-zero
ver=$(sed -n 's/^Version: //p' DEBIAN/control)
grep -q "^version = \"$ver\"" Cargo.toml || { echo "Cargo.toml and DEBIAN/control disagree on the version" >&2; exit 1; }
./cross.sh
bin=target/a64/aarch64-unknown-linux-musl/release/$pkg
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 0755 "$root"
A=$root/usr/share/APPLaunch D=$root/usr/share/doc/$pkg
install -d "$root/DEBIAN" "$A/applications" "$A/bin" "$A/share/images" "$D"
install -m 0644 DEBIAN/control "$root/DEBIAN/control"
install -m 0644 $pkg.desktop "$A/applications/$pkg.desktop"
install -m 0755 "$bin" "$A/bin/$pkg"
install -m 0644 icon.png "$A/share/images/$pkg.png"
install -m 0644 LICENSE "$D/copyright"
install -m 0644 LICENSES/* "$D/"
mkdir -p out
dpkg-deb --root-owner-group --build "$root" "out/${pkg}_${ver}_arm64.deb"
