#!/bin/sh
# Run after build.sh and license generation. Native host only.
set -eu
app_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$app_dir"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
case "$arch" in arm64) arch=aarch64 ;; esac
case "$(uname -s)" in Darwin) platform=macos ;; Linux) platform=linux ;; *) exit 1 ;; esac
if [ "$platform" = macos ] && [ "$arch" != aarch64 ]; then
    printf '%s\n' 'macOS packages require Apple Silicon.' >&2
    exit 1
fi
python3 scripts/release-inputs.py --check dist/codex-mini
name="codex-mini-$version-$platform-$arch"
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT HUP INT TERM
package="$staging/$name"
mkdir -p "$package" dist
# The notice file is generated for this target by cargo-about. Fail if absent.
cp dist/THIRD_PARTY_LICENSES.html "$package/"
cp dist/BUILD_INFO.json dist/LICENSES_INFO.json LICENSE README.md DESIGN.md THIRD_PARTY_NOTICES.md "$package/"
cp -R licenses docs "$package/"
mkdir -p "$package/scripts"
cp scripts/install-rtk.sh "$package/scripts/"
if [ "$platform" = macos ]; then
    bundle="$package/Codex Mini.app/Contents"
    mkdir -p "$bundle/MacOS" "$bundle/Resources"
    cp dist/codex-mini "$bundle/MacOS/"
    cat > "$bundle/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Codex Mini</string>
<key>CFBundleIdentifier</key><string>io.github.G1rmmr.codex-mini</string>
<key>CFBundleExecutable</key><string>codex-mini</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleIconFile</key><string>codex-mini</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    iconset="$staging/codex-mini.iconset"
    mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" assets/codex-mini-source.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
        double=$((size * 2))
        sips -z "$double" "$double" assets/codex-mini-source.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$bundle/Resources/codex-mini.icns"
    mkdir -p "$bundle/Resources/licenses"
    cp LICENSE THIRD_PARTY_NOTICES.md "$bundle/Resources/licenses/"
    cp dist/THIRD_PARTY_LICENSES.html "$bundle/Resources/licenses/dependency-licenses.html"
    cp -R licenses/. "$bundle/Resources/licenses/"
    # Ad-hoc signing satisfies the local arm64 loader. This is not notarization.
    codesign --force --sign - "$package/Codex Mini.app"
    codesign --verify --deep --strict "$package/Codex Mini.app"
    # Signing changes the Mach-O bytes. Describe the executable we distribute.
    python3 scripts/release-inputs.py --record-build "$bundle/MacOS/codex-mini" --build-info "$package/BUILD_INFO.json"
    ditto -c -k --keepParent "$package" "dist/$name.zip"
    image="$staging/image"
    mkdir "$image"
    ditto "$package/Codex Mini.app" "$image/Codex Mini.app"
    ln -s /Applications "$image/Applications"
    hdiutil create -ov -format UDZO -volname "Codex Mini" -srcfolder "$image" "dist/$name.dmg"
    hdiutil verify "dist/$name.dmg"
else
    cp dist/codex-mini "$package/"
    tar -czf "dist/$name.tar.gz" -C "$staging" "$name"
    deb="$staging/deb"
    install -Dm755 "$package/codex-mini" "$deb/usr/bin/codex-mini"
    install -Dm644 assets/codex-mini.png "$deb/usr/share/pixmaps/codex-mini.png"
    mkdir -p "$deb/DEBIAN" "$deb/usr/share/applications" "$deb/usr/share/doc/codex-mini"
    cp -R "$package/licenses" "$package/docs" "$package/THIRD_PARTY_LICENSES.html" "$package/THIRD_PARTY_NOTICES.md" "$package/README.md" "$deb/usr/share/doc/codex-mini/"
    cp LICENSE "$deb/usr/share/doc/codex-mini/copyright"
    cat > "$deb/usr/share/applications/codex-mini.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Codex Mini
Exec=codex-mini
Icon=codex-mini
Terminal=false
Categories=Development;
DESKTOP
    mkdir -p "$staging/debian"
    printf 'Source: codex-mini\nSection: devel\nPriority: optional\nMaintainer: G1rmmr <noreply@users.noreply.github.com>\n\nPackage: codex-mini\nArchitecture: any\nDescription: Native Codex desktop client\n' > "$staging/debian/control"
    deps=$(cd "$staging" && dpkg-shlibdeps -O -e"$deb/usr/bin/codex-mini")
    cat > "$deb/DEBIAN/control" <<CONTROL
Package: codex-mini
Version: $version
Architecture: $(dpkg --print-architecture)
Maintainer: G1rmmr <noreply@users.noreply.github.com>
Section: devel
Priority: optional
Depends: ${deps#shlibs:Depends=}, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libwayland-client0
Description: Native desktop client for the Codex CLI
CONTROL
    dpkg-deb --root-owner-group --build "$deb" "dist/$name.deb"
    dpkg-deb --info "dist/$name.deb"
fi

python3 scripts/check-publication.py --archive "dist/$name.$([ "$platform" = macos ] && printf zip || printf tar.gz)"
