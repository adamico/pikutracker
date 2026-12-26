# pikutracker

A keyboard-driven desktop tracker for writing PICO-8 music. You compose in a Project with more room than a Cart has, then Export the music into a PICO-8 Cart.

You can listen to a Tune and read the manual on the [website](https://adamico.github.io/pikutracker/).

What pikutracker does:

- Song, Chain and Phrase panes on one screen, with 4 Tracks, one per PICO-8 channel.
- PICO-8 Export writes only the SFX and Patterns the Project claims, so the Cart's code, graphics, map and other sounds stay as they are.
- Import the music of a `.p8` or `.p8.png` Cart, or a Standard MIDI File.
- Playback emulates PICO-8's sound chip and is checked against recordings of real PICO-8.

## Install

Download the archive for Linux, Windows or macOS from [GitHub Releases](https://github.com/adamico/pikutracker/releases) and run `pikutracker` from it. On Linux:

```sh
tar -xzf pikutracker-X.Y.Z-x86_64-linux.tar.gz
./pikutracker-X.Y.Z-x86_64-linux/pikutracker
```

The Windows and macOS builds aren't signed. The manual explains [how to open them](PIKUTRACKER_MANUAL.md#install).

To build from source, run `cargo run --release -p pikutracker`. You need a C compiler, which builds the bundled Ogg Vorbis encoder.

![The pikutracker screen. On the left, the Phrase pane shows the 8 Steps of Phrase 01, from A-2 down to D-2 and back up to G-2, under its settings and the NOTE, INST, VOL and FX column headers. In the middle, the Chain pane shows Chain 00, which lists Phrases 00, 00 and 01; below it, the Song pane: in row 00, Track 1 plays Chain 00 and Track 2 plays Chain 02; in row 01 they play Chains 01 and 03. On the right, the Multitrack shows the Song as it plays: Track 1's and Track 2's Steps in time order, with Song rows 00 and 01 numbered in its gutter.](docs/images/song-chain-phrase.png)

## First steps

A new Project opens with the cursor in the Song pane.

1. Press Ctrl+Shift+N to put a new Chain under the cursor, then Shift+Tab to move to the Chain pane.
2. Press Ctrl+Shift+N again for a new Phrase, then Shift+Tab to move to the Phrase pane.
3. Type notes with Z–M (lower octave) and Q–U (upper octave), and press Space to hear the Phrase.
4. Press Ctrl+S to save the Project, and Ctrl+E to [Export](PIKUTRACKER_MANUAL.md#export) it.

Ctrl+H shows the keys in the app.

## Learn more

The manual, [`PIKUTRACKER_MANUAL.md`](PIKUTRACKER_MANUAL.md), covers the rest. Each release archive carries a copy for its own version.

- [How a Song is built](PIKUTRACKER_MANUAL.md#how-a-song-is-built): the panes, Songs, Chains, Phrases and Steps
- [Coming from the M8](PIKUTRACKER_MANUAL.md#coming-from-the-m8)
- [Export](PIKUTRACKER_MANUAL.md#export): PICO-8, Picotron, C64, Audio and Nekomata
- [Default shortcuts](PIKUTRACKER_MANUAL.md#default-shortcuts), with the M8-style ones
- [Settings](PIKUTRACKER_MANUAL.md#settings): key presets and rebinding
- [Changelog](CHANGELOG.md)

## Licence

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE); you may use it under either. Third-party notices are in `THIRD_PARTY_LICENSES`, and `pikutracker --licenses` prints them.

pikutracker is an independent project. It is not affiliated with or endorsed by Lexaloffle or Dirtywave, and it includes no PICO-8 code.
