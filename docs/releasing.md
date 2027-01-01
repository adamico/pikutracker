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

## Before it

If Nekomata Export, the synth or the supported nekomata version changed since the last release, check that Nekomata Export still sounds like the tracker:

```sh
scripts/measure-nekomata-export.sh /path/to/nekomata
```

It needs a nekomata 4.3 or later binary. CI doesn't run it, and neither does `scripts/release.sh`. It prints how far each test Project is from the tracker, and fails when one is over its limit, naming it and by how much. Add Project names to measure only those.

When a Project is over its limit, fix the Export, or listen to the two sounds in the folder it prints: `tracker.wav` and `bounces/song/mix.wav`. The limits are in `crates/pikutracker-core/tests/nekomata_fidelity/limits.rs`. [ADR 0044](adr/0044-nekomata-export-plays-samples-of-our-synth.md) says how they are set.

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
