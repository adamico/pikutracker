# Changelog

Each release has a `## X.Y.Z` section. The release workflow uses that section as the release notes. Changes since the last release are listed under `## Unreleased`, which `scripts/release.sh` renames.

## Unreleased

### Breaking changes

- Projects saved by 0.1.0 don't open: the Song now has 4 Tracks, one per PICO-8 channel, in place of 8 Tracks and Export Tracks.
- In `config.ron`, the `Export` action is now `ExportMenu`.
- A Project holds at most 8 Custom Instruments, numbered 8 to F, and Custom Instrument 8 always Exports to SFX 0, 9 to SFX 1 and so on.
- Fill is gone. A Phrase has a loop start and end instead, read as PICO-8 reads an SFX's.

### New

- One screen shows the Phrase, Chain and Song panes beside the Multitrack, which lays out the Song's Steps in time as it plays.
- Windows taller than wide get a portrait layout, with the Multitrack below the other panes.
- The Export menu (Ctrl+E) lists every Export and reopens on the last one you chose.
- Picotron Export writes each Tune to a music file in a `.p64` Cart, and unused Phrases as sound effects.
- C64 Export writes a GoatTracker song (`.sng`) for the SID's 3 Voices.
- Audio Export writes each Tune, and each Phrase no Chain uses, as an Ogg Vorbis file with loop points.
- Nekomata Export writes songs for the nekomata game engine.
- Song rows carry Loop start, Loop back and Stop marks, in any mix.
- Tunes can be named (Alt+N). Picotron, Audio and Nekomata Exports use the names.
- PICO-8 Export can create a New Cart, and names the place or the fix for everything that stops it.
- Cart Import brings in all of a Cart's music as one Song, and keeps SFX loops as Phrase loops.
- Help (Ctrl+H) lists the keys of the pane, list or dialog you are in, as you have bound them.
- The Pen keeps the instrument, volume and effect for new notes, as well as the octave.
- Shift+Arrows select, and Alt+Up and Alt+Down move the selected rows.
- Change Speed sets one Speed everywhere, and Scale Speed (Alt+T) multiplies Speeds by a ratio.
- The manual, `PIKUTRACKER_MANUAL.md`, covers all of this and comes with each release.

### Fixed

- Slides to volume 0 play and Export as PICO-8 plays them.
- Ghost notes play and show as PICO-8 plays and shows them.
- Projects whose SFX Instruments loop past Step 32 open again.

## 0.1.0

The first release of pikutracker, a keyboard-driven desktop tracker for composing PICO-8 music.

- Compose in Song, Chain and Phrase panes shown together, with 8 Tracks to try parts before choosing up to 4 Export Tracks.
- Write Steps with PICO-8's 8 Built-in Instruments, or design SFX Instruments and Waveform Instruments in a full-screen Instrument view.
- Hear the Project through an emulation of PICO-8's sound, checked against recordings of real PICO-8, with Follow, Mute and Solo.
- Import the SFX and Patterns of a `.p8` or `.p8.png` Cart, or a Standard MIDI File, into a Project.
- Save the Project as one standalone `.ptrk` file.
- Export into the Claim of a Target Cart. Export writes only inside the Claim and leaves the Cart's code, graphics, map and other SFX and Patterns untouched; if anything does not fit, it changes nothing and lists every problem.
- Undo and redo every change, Clone and Deep clone Chains and Phrases, and copy, cut, paste and nudge selections.
- Switch to the M8-style key preset or rebind keys in a hand-edited `config.ron`.

### Known limits

- Linux x86_64 only, and ALSA (`libasound`) is required.
- No installer and no desktop launcher entry: unpack the archive and run the binary.
- A Cart does not record which Projects claim it. When two Projects Export into one Cart, give them separate Claims by hand: a slot one Project claims but leaves empty looks free to the other. If they overlap, the next Export asks before overwriting the changed bytes.
