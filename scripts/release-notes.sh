#!/usr/bin/env bash
# Prints a version's section of CHANGELOG.md, or of the changelog named in CHANGELOG.
#
# Usage: scripts/release-notes.sh VERSION
set -euo pipefail

version=${1:?usage: release-notes.sh VERSION}
changelog=${CHANGELOG:-$(dirname "${BASH_SOURCE[0]}")/../CHANGELOG.md}

notes=$(awk -v version="$version" '
    /^## / { if (found) exit; if ($2 == version) { found = 1; next } }
    found
' "$changelog")
if [[ -z ${notes//[[:space:]]/} ]]; then
    echo "error: $changelog has no '## $version' section" >&2
    exit 1
fi
printf '%s\n' "$notes"
