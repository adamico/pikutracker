# Changelog

Each release has a `## X.Y.Z` section. The release workflow uses that section as the release notes. Changes since the last release are listed under `## Unreleased`, which `scripts/release.sh` renames.

## Unreleased

- Nekomata Export plays PICO-8's own waves for every Built-in Instrument, from samples it writes to the game's `sfx/` folder. Exported songs now need nekomata 4.0 or later. Instrument files from earlier Exports keep their old sound: delete them from the game's `instruments/` folder, then export again.
- Noise in Nekomata Export gets brighter and louder with pitch, as it does in the tracker. A Phrase that plays noise is written once for each transpose it is played at.
- Nekomata Export carries over BUZZ, DETUNE and DAMPEN. Phrases that play one Instrument with different filters each get their own instrument file, such as `song_saw_buzz`.
- Nekomata Export plays each Waveform Instrument from the wave you drew, with its Bass, DETUNE and DAMPEN.
- Nekomata Export plays each SFX Instrument with its own notes, Speed, effects, loop and filters, at every pitch the Project uses. Arpeggios play on it too. A slide becomes a new note, and the Log lists it. The Log also lists a note transposed too far to play. Its instrument file's name ends in `_sfx`, and a Custom Instrument's DAMPEN is in its file's name.
- Nekomata Export carries over NOIZ on noise, at every pitch the Project uses. REVERB is the only filter it loses, and the Log lists it only where the tracker plays it.
- Nekomata Export plays fades in and out across the Step, moves the volume across a slide, and lets a drop fall as it does in the tracker. A Phrase with any of these gets several nekomata steps per Step.
- Nekomata Export plays each repeat of a Phrase loop from how the loop ended. A note held into a loop is no longer silent, or at the wrong pitch or volume, on the repeats.
- Nekomata Export plays every arpeggio at its own pitches and rate, on every repeat of a Phrase loop. A Phrase with an arpeggio that one nekomata command can't play exactly gets several nekomata steps per Step.

## 0.2.0

### Breaking changes

- Projects saved by 0.1.0 don't open: the Song now has 4 Tracks, one per PICO-8 channel, in place of 8 Tracks and Export Tracks.
- In `config.ron`, the `Export` action is now `ExportMenu`.
- A Project holds at most 8 Custom Instruments, numbered 8 to F, and Custom Instrument 8 always Exports to SFX 0, 9 to SFX 1 and so on.
- I removed Fill. A Phrase now has a loop start and end, which work like those of a PICO-8 SFX.

### New

- pikutracker now has builds for Windows and macOS (Apple Silicon and Intel).
- The Phrase, Chain and Song panes are on one screen, next to the new Multitrack, which shows the Song's Steps as they play.
- Windows taller than wide get a portrait layout, with the Multitrack below the other panes.
- The Export menu (Ctrl+E) lists every Export and reopens on the last one you chose.
- Picotron Export writes each Tune to a music file in a `.p64` Cart, and unused Phrases as sound effects.
- C64 Export writes a GoatTracker song (`.sng`) for the SID's 3 Voices.
- Audio Export writes each Tune, and each Phrase no Chain uses, as an Ogg Vorbis file with loop points.
- Nekomata Export writes songs for the nekomata game engine.
- You can mark Song rows with Loop start, Loop back and Stop, and combine them.
- You can name Tunes (Alt+N). Picotron, Audio and Nekomata Exports use the names.
- PICO-8 Export can create a New Cart. When it can't export, it tells you where the problem is or how to fix it.
- Cart Import brings in all of a Cart's music as one Song, and keeps SFX loops as Phrase loops.
- Help (Ctrl+H) shows the keys for the pane, list or dialog you're in, including the ones you changed.
- The Pen remembers the instrument, volume and effect for new notes, and not only the octave.
- Shift+Arrows select, and Alt+Up and Alt+Down move the selected rows.
- Change Speed sets one Speed everywhere, and Scale Speed (Alt+T) multiplies Speeds by a ratio.
- There's now a manual, `PIKUTRACKER_MANUAL.md`, and each release includes it.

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
