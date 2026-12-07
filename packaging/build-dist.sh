#!/bin/bash
# Build the finished instrument into dist/: the program, a script that starts it, and a .deb package.
#
#   packaging/build-dist.sh
#   packaging/build-dist.sh --version [commit]    prints the package version a build would carry
#
# Run from anywhere; it works from the repository root. Beyond what building the instrument needs,
# it needs jq, dpkg-deb and objdump (from binutils). ST.PLAY.25.
#
# implements: CAP.PACKAGING.BUILD
# uses: CAP.UI.RUN
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

if ! command -v jq >/dev/null; then
    echo "build-dist.sh needs jq to read cargo's metadata: sudo apt install jq" >&2
    exit 1
fi
# Cargo is asked for the program's version and for where it builds, so that a build directory
# named by CARGO_TARGET_DIR or a cargo setting is found as well as the usual target/.
METADATA=$(cargo metadata --format-version 1 --no-deps)
VERSION=$(jq -r '.packages[] | select(.name == "phaisor-ui") | .version' <<<"$METADATA")
TARGET=$(jq -r '.target_directory' <<<"$METADATA")
ARCH=$(dpkg --print-architecture)
NAME=phaisor-synth

# **The package's version changes with every commit**: the program's version, then +git, the
# number of commits in the history, a dot and the short hash, and .dirty where the working tree has
# uncommitted changes. Debian orders by the count, so a later build installs over an earlier one;
# with the same version on every build, apt would keep the program already installed. Without git,
# the program's version alone.
package_version() {
    local commit=${1:-HEAD}
    local count hash
    if ! count=$(git rev-list --count "$commit" 2>/dev/null) \
        || ! hash=$(git rev-parse --short=8 "$commit" 2>/dev/null); then
        echo "$VERSION"
        return
    fi
    local version="$VERSION+git$count.$hash"
    if [ "$commit" = HEAD ] && [ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ]; then
        version="$version.dirty"
    fi
    echo "$version"
}

if [ "${1:-}" = --version ]; then
    package_version "${2:-HEAD}"
    exit 0
fi
PACKAGE_VERSION=$(package_version)

# `--locked`: built from exactly the dependency versions in Cargo.lock, or not at all.
cargo build --locked --profile dist -p phaisor-ui --bin phaisor-ui

rm -rf dist
mkdir -p dist
cp "$TARGET/dist/phaisor-ui" "dist/$NAME"
# implements: CAP.PACKAGING.START
# uses: CAP.UI.RUN
cat > dist/run.sh <<'RUN'
#!/bin/bash
# Start the finished instrument built beside this script.
exec "$(dirname "$(readlink -f "$0")")/phaisor-synth" "$@"
RUN
chmod +x dist/run.sh

# The .deb: the program in /usr/bin, a menu entry, the icon, the copyright file and the third-party
# notices.
# implements: CAP.PACKAGING.DEB
# uses: CAP.UI.RUN
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
install -Dm755 "dist/$NAME" "$STAGE/usr/bin/$NAME"
install -Dm644 packaging/phaisor-synth.desktop "$STAGE/usr/share/applications/$NAME.desktop"
install -Dm644 crates/ui/icons/icon.png "$STAGE/usr/share/icons/hicolor/512x512/apps/$NAME.png"
install -Dm644 packaging/copyright "$STAGE/usr/share/doc/$NAME/copyright"
# Compressed, as Debian policy asks of plain-text documentation that is not small; `-n` leaves out
# the name and time, so the same notices give the same bytes.
gzip -9n <THIRD-PARTY-NOTICES >"$STAGE/usr/share/doc/$NAME/THIRD-PARTY-NOTICES.gz"
chmod 644 "$STAGE/usr/share/doc/$NAME/THIRD-PARTY-NOTICES.gz"
mkdir -p "$STAGE/DEBIAN"
SIZE=$(du -sk "$STAGE/usr" | cut -f1)
# **The C library version the program needs, read from the program**: the newest GLIBC_ symbol
# version it links against. `Depends` carries it, so apt refuses the package on a system whose C
# library is older instead of installing a program that will not start.
LIBC=$(objdump -T "dist/$NAME" | { grep -o 'GLIBC_[0-9][0-9.]*' || true; } | sed 's/^GLIBC_//' \
    | sort -u -V | tail -1)
if [ -z "$LIBC" ]; then
    echo "No C library version could be read from dist/$NAME with objdump -T." >&2
    exit 1
fi
sed -e "s/@VERSION@/$PACKAGE_VERSION/" -e "s/@ARCH@/$ARCH/" -e "s/@SIZE@/$SIZE/" \
  -e "s/@LIBC@/$LIBC/" packaging/control > "$STAGE/DEBIAN/control"
# The checksum of every installed file, which `dpkg --verify` and `debsums` check an installation
# against.
(cd "$STAGE" && find usr -type f -print0 | sort -z | xargs -0 md5sum) >"$STAGE/DEBIAN/md5sums"
chmod 644 "$STAGE/DEBIAN/md5sums"
dpkg-deb --root-owner-group --build "$STAGE" "dist/${NAME}_${PACKAGE_VERSION}_${ARCH}.deb" >/dev/null

echo "Built:"
ls -la dist
