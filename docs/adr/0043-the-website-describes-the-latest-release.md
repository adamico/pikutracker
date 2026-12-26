# The website describes the latest release

The website in `site/` takes the manual, the changelog, the screenshot and the download link from the latest release's tag, as nekomata's does, and not from `main`. A visitor downloads that release, so a manual from `main` would describe keys and Exports they don't have. The front page's text and its Tunes come from `main`.

## Consequences

- A change to the manual shows on the site when the next release is published. A change to `site/` shows at once, so front page text about an unreleased feature waits for its release.
- Nothing is published while the latest release has no `PIKUTRACKER_MANUAL.md`. The site first goes online with 0.2.0.
- A release runs the workflow for its tag, but the `github-pages` environment accepts only `main` by default. The release therefore starts the workflow again on `main`.
- The Tunes' audio and pictures are made by the `site_assets` example and committed, so building the site needs Node and not Rust. They can fall behind the synth and the screen until someone runs it again.
