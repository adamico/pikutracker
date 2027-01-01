#!/usr/bin/env bash
# Measures how far Nekomata Export sounds from the tracker, and fails when a Project is over its limit.
# docs/releasing.md says when to run it, and ADR 0044 what it measures.
#
# Usage: scripts/measure-nekomata-export.sh NEKOMATA [PROJECT ...]
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/measure-nekomata-export.sh NEKOMATA [PROJECT ...]

Exports the test Projects, bounces them with NEKOMATA, a nekomata 4.3 or later binary, and
compares each bounce with the tracker's own sound. Prints the differences, and fails when a
Project is over its limit. With Project names, measures only those.

  bands dB   the mean difference per third-octave band from 100 Hz to 8 kHz, over short windows
  level dB   the median difference in level: below 0, nekomata is quieter

The limits, and the Projects whose feature isn't built yet, are in
crates/pikutracker-core/tests/nekomata_fidelity/limits.rs.
EOF
}

fail() {
    echo "error: $1" >&2
    exit 1
}

case "${1:-}" in
    -h | --help) usage; exit 0 ;;
    "") usage >&2; exit 1 ;;
esac

nekomata=$(command -v -- "$1") || fail "no nekomata binary at $1"
[[ $nekomata == /* ]] || nekomata=$PWD/$nekomata
shift
version=$("$nekomata" --version 2>/dev/null) || fail "$nekomata --version failed: is it nekomata?"
[[ $version =~ ^nekomata\ ([0-9]+)\.([0-9]+)\. ]] || fail "$nekomata is not nekomata: its version is '$version'"
major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]}
((major > 4 || (major == 4 && minor >= 3))) ||
    fail "$version is too old: bouncing a song needs nekomata 4.3 or later"

cd "$(dirname "${BASH_SOURCE[0]}")/.."
echo "Measuring with $version"
PIKUTRACKER_NEKOMATA=$nekomata PIKUTRACKER_MEASURED_PROJECTS=$* \
    cargo test --release --quiet --locked -p pikutracker-core --test nekomata_fidelity -- \
    --ignored --exact --nocapture nekomata_export_sounds_like_the_tracker
