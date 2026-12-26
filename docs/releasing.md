# Releasing

```sh
scripts/release.sh 0.2.0
```

Run it on an up-to-date `main` with nothing uncommitted. It asks no questions, and it publishes the release.

It needs `gh`, logged in, and two cargo tools:

```sh
cargo install --locked cargo-deny
cargo install --locked cargo-about@0.9.3 --features cli
```

cargo-about has to be the version `.github/workflows/ci.yml` installs, because another version can write `THIRD_PARTY_LICENSES` differently.

## What it does

1. Checks that the version is newer than the last release and that `## Unreleased` in `CHANGELOG.md` has entries.
2. Sets the version, renames `## Unreleased` to the version, and runs CI's licence, format, lint and test checks on the result.
3. Commits `Release 0.2.0` and tags it `v0.2.0`, then commits `Start 0.3.0-dev` with an empty `## Unreleased`.
4. Pushes both commits and the tag to `main` together.
5. Waits for the release workflow, which runs CI again, builds the archives for Linux, Windows and macOS and drafts the release, then publishes the draft.

Publishing the release also updates the [website](../site/README.md), which describes the latest release.

## When it stops

**Before the push**, it undoes its edits, commits and tag. Fix what it reports and run it again.

**After the push**, the version is tagged but not published, and running the script again refuses the tag. Look at the run on the [Actions page](https://github.com/adamico/pikutracker/actions/workflows/release.yml):

- If the run passed, or passes after `gh run rerun RUN_ID --failed`, publish the draft with `gh release edit v0.2.0 --draft=false --latest`.
- If it needs a fix in the code, leave that tag unpublished. Fix `main`, move the version's changelog entries back under `## Unreleased`, and release the next patch version.
