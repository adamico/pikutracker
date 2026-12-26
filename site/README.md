# The website

The source of <https://adamico.github.io/pikutracker/>: a front page, the manual and the changelog. It describes the latest release, not `main` ([ADR 0043](../docs/adr/0043-the-website-describes-the-latest-release.md)).

```sh
npm ci
npm run build
npm run serve
```

This previews the working tree at <http://localhost:3537>. `npm run build -- --release v0.2.0` builds what that release's site shows, from its tag.

- `lib/pages.mjs` holds the front page's text. The manual and the changelog come from `PIKUTRACKER_MANUAL.md` and `CHANGELOG.md` at the repository's root.
- `npm test` checks the built pages. `npm run test:browser` plays a Tune in Chromium and needs Playwright (`npm install --no-save playwright`).

## Adding a Tune

1. Make a folder in `tunes/` with the Project as `tune.ptrk`. It has to hold exactly one Tune. Clear its Target Cart, so that people who download it don't Export into a Cart they lack.
2. Add an `about.json` like the ones there.
3. Run `cargo run --release -p pikutracker-core --example site_assets` from the repository's root. It writes every Tune's `tune.ogg` and `screen.png`.

The same command writes the app's glyphs to `src/fonts/glyphs.txt`. If they changed, `python3 make-font.py` makes the headings' font from them; it needs `fonttools` and `brotli`.

## Publishing

`.github/workflows/site.yml` builds and tests the site on every push that touches it. On `main`, and when a release comes out, it also publishes to GitHub Pages. It publishes nothing while the latest release has no manual, as 0.1.0 hasn't.

GitHub Pages has to be on, with **GitHub Actions** as its source, in the repository's [Pages settings](https://github.com/adamico/pikutracker/settings/pages).
