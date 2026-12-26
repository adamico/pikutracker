#!/usr/bin/env bash
# Releases a version, from a clean and up-to-date main to the published GitHub release.
# docs/releasing.md says what it does and what to do when it stops.
#
# Usage: scripts/release.sh VERSION
set -euo pipefail

readonly EDITED_FILES=(Cargo.toml Cargo.lock CHANGELOG.md THIRD_PARTY_LICENSES)

fail() {
    echo "error: $1" >&2
    exit 1
}

step() {
    printf '\n==> %s\n' "$1"
}

need() {
    command -v "$1" >/dev/null || fail "$1 is missing: $2"
}

unreleased_section() {
    awk '/^## / { if (found) exit; if ($2 == "Unreleased") { found = 1; next } } found' CHANGELOG.md
}

generate_licences() {
    cargo about generate --workspace --frozen --fail about.hbs -o "$1"
}

# THIRD_PARTY_LICENSES names the workspace's own version, so it changes with it.
set_version() {
    sed --in-place "s/^version = \".*\"/version = \"$1\"/" Cargo.toml
    cargo update --workspace --offline --quiet
    generate_licences THIRD_PARTY_LICENSES
}

commit_edits() {
    git commit --quiet --message "$1" -- "${EDITED_FILES[@]}"
}

undo_until_pushed() {
    local status=$?
    if [[ $status != 0 && -n ${start:-} && -z ${pushed:-} ]]; then
        if [[ -n ${tagged:-} ]]; then git tag --delete "$tag" >/dev/null; fi
        git reset --quiet --soft "$start"
        git restore --source="$start" --staged --worktree -- "${EDITED_FILES[@]}"
        echo "Nothing was pushed, and the release edits were undone." >&2
    fi
}

run_checks() {
    cargo deny check licenses
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    python3 -I scripts/check-no-comments.py crates
    cargo test --workspace --locked
}

release_run() {
    gh run list --workflow release.yml --commit "$(git rev-parse "$tag^{commit}")" \
        --limit 1 --json databaseId --jq '.[].databaseId'
}

wait_for_release_run() {
    local id
    for _ in {1..24}; do
        id=$(release_run)
        if [[ -n $id ]]; then
            echo "$id"
            return
        fi
        sleep 5
    done
    return 1
}

version=${1:-}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "usage: scripts/release.sh X.Y.Z"
tag=v$version
IFS=. read -r major minor _ <<<"$version"
next_version=$major.$((minor + 1)).0-dev
cd "$(dirname "${BASH_SOURCE[0]}")/.."

step "Check that $tag can be released"
need cargo "see https://rustup.rs"
need cargo-deny "cargo install --locked cargo-deny"
need cargo-about "cargo install --locked cargo-about@0.9.3 --features cli"
need gh "see https://cli.github.com"
gh auth status >/dev/null || fail "gh is not logged in: run gh auth login"
[[ $(git branch --show-current) == main ]] || fail "switch to main first"
[[ -z $(git status --porcelain) ]] || fail "the working tree has uncommitted changes"
git fetch --quiet --tags origin main
[[ $(git rev-parse HEAD) == $(git rev-parse FETCH_HEAD) ]] || fail "main differs from origin/main"
latest=$(git tag --list 'v*' --sort=-version:refname | head -n 1)
if [[ -n $latest ]]; then
    [[ $latest != "$tag" ]] || fail "$tag already exists"
    [[ $(printf '%s\n' "$latest" "$tag" | sort --version-sort | tail -n 1) == "$tag" ]] ||
        fail "$version is lower than the latest release, ${latest#v}"
fi
unreleased_section | grep --quiet '^- ' || fail "CHANGELOG.md has no entries under '## Unreleased'"

scratch=$(mktemp --directory)
trap 'undo_until_pushed; rm -r "$scratch"' EXIT
start=$(git rev-parse HEAD)

step "Check the licence notices"
cargo fetch --locked
generate_licences "$scratch/licences"
cmp "$scratch/licences" THIRD_PARTY_LICENSES ||
    fail "THIRD_PARTY_LICENSES is out of date, or your cargo-about is not the version in .github/workflows/ci.yml"

step "Set the version to $version and run the checks"
set_version "$version"
sed --in-place "s/^## Unreleased$/## $version/" CHANGELOG.md
run_checks

step "Commit and tag $version, then start $next_version"
commit_edits "Release $version"
git tag --annotate "$tag" --message "$tag"
tagged=1
set_version "$next_version"
sed --in-place "s/^## $version$/## Unreleased\n\n&/" CHANGELOG.md
commit_edits "Start $next_version"

step "Push main and $tag"
git push --atomic origin main "$tag"
pushed=1

step "Wait for the release workflow"
stopped="$tag is pushed but not published. See 'When it stops' in docs/releasing.md"
run_id=$(wait_for_release_run) || fail "no release run appeared. $stopped"
gh run watch "$run_id" --exit-status --interval 15 || fail "release run $run_id did not pass. $stopped"

step "Publish $tag"
gh release edit "$tag" --draft=false --latest || fail "$stopped"
