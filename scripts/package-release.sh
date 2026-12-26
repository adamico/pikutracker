#!/usr/bin/env bash
# Builds a release archive for each platform, and SHA256SUMS.
#
# Usage: scripts/package-release.sh VERSION OUT_DIR PLATFORM=BINARY...
#
# A binary that ends in .exe goes into a .zip, any other into a .tar.gz.
set -euo pipefail

# The one place that names the app in the release.
readonly APP_NAME=pikutracker

usage="usage: package-release.sh VERSION OUT_DIR PLATFORM=BINARY..."
version=${1:?$usage}
out_dir=$(realpath --canonicalize-missing "${2:?$usage}")
shift 2
[[ $# -gt 0 ]] || { echo "$usage" >&2; exit 1; }

declare -A binaries
for pair in "$@"; do
    binaries[${pair%%=*}]=$(realpath --canonicalize-existing "${pair#*=}")
done
cd "$(dirname "${BASH_SOURCE[0]}")/.."

mkdir -p "$out_dir"
for platform in "${!binaries[@]}"; do
    binary=${binaries[$platform]}
    name="$APP_NAME-$version-$platform"
    folder="$out_dir/$name"
    extension=
    if [[ $binary == *.exe ]]; then extension=.exe; fi

    mkdir "$folder"
    install -m 755 "$binary" "$folder/$APP_NAME$extension"
    install -m 644 README.md PIKUTRACKER_MANUAL.md CHANGELOG.md LICENSE-MIT LICENSE-APACHE \
        THIRD_PARTY_LICENSES config.example.ron "$folder/"

    if [[ -n $extension ]]; then
        (cd "$out_dir" && zip --quiet --recurse-paths "$name.zip" "$name")
    else
        tar --create --gzip --sort=name --owner=0 --group=0 --numeric-owner \
            --file "$folder.tar.gz" --directory "$out_dir" "$name"
    fi
    rm -r "${folder:?}"
done

(cd "$out_dir" && sha256sum "$APP_NAME-$version"-* >SHA256SUMS)
