# Audio Export writes each Tune and Loose Phrase as an Ogg Vorbis file

Audio Export is a third Export beside PICO-8 Export and Picotron Export. It writes each Tune ([ADR 0034](0034-picotron-export-writes-one-file-per-tune.md)), and each Loose Phrase as a game's sound effect, to its own `.ogg` file. The file sounds as the tracker plays it: our synth renders the Project directly, with the saturating mix ([ADR 0011](0011-the-mix-saturates-as-pico8-does.md)), rather than a compiled Cart. So Audio Export needs no Target Cart and no Claim, and refuses only the pitches PICO-8 could not play ([ADR 0008](0008-export-refuses-out-of-range-pitches-it-would-hear.md)). A Song too big for a Cart still exports, because a recording has no slots to run out of. The files are throwaway output: the Project neither saves a target for them nor owns them.

## Considered Options

- **Render a compiled Cart.** Rejected: it would add Cart limits that a recording doesn't have, and the Player already plays the Project as the user hears it.
- **One file for the whole Song.** Rejected: a game starts each Tune on its own, as Picotron Export already assumes.
- **Play the loop N times, then fade out.** Rejected: a game cannot loop such a file seamlessly.
- **An Audio Target saved in the `.ptrk`, owned like the Picotron Target.** Rejected: nobody edits these files in another program, so there is nothing to keep in sync and no hashes or Leftover files to handle.
- **A pure-Rust Vorbis encoder** (`vorbis-enc`, `oxivorbis`, …). Not chosen yet: in December 2026 they were weeks old, with almost no users. `vorbis_rs` builds aoTuV from bundled C, with no system library, and is widely used. Both take planar f32, so moving to pure Rust later is cheap.
- **Ogg Opus.** Rejected: it would need resampling to 48 kHz, and ".ogg" means Vorbis to game engines.

## Consequences

- Each file is Ogg Vorbis, mono, at the synth's 22050 Hz, quality q6, with no setting.
- A Tune renders its intro once and its looped part once. The file ends at the Tune's last Tick, cutting off any REVERB or release still sounding. When the Tune loops, the loop point is written in samples as `LOOPSTART` and `LOOPLENGTH` Vorbis comments. A Tune that ends on a Stop gets no loop comments.
- When the whole Song is one Tune, its Song rows are rendered straight through in order: a Stop, a Loop back or an empty Song row inside it neither ends nor jumps the render. Only its last row's Loop back sets the loop comments, since the loop ends where the file does. A Loop back that returns to an empty Song row ends playback, so it gets no loop comments.
- A Loose Phrase sounds as it does played on its own in the Phrase pane: its own Speed, its Steps up to its length, nothing past Step 32. A Phrase loop is treated as a Tune's loop is. Steps past 32 inside the length or the Phrase loop ([ADR 0022](0022-phrases-loop-as-sfx-do.md)) are in the file as silence, so its length and loop comments match playback. A Loose Phrase with no Step that sounds still gets its file, silent for its whole length, as the other Exports write it.
- All 4 Tracks are rendered whatever is muted or soloed. The render uses its own Player, so the Play the user is hearing goes on undisturbed.
- Tunes are named `<project>_N_name.ogg`, or `<project>_N.ogg` when unnamed, with N as in Picotron Export. Loose Phrases are named `<project>_sfx_NN.ogg`, with NN the Phrase number in two hex digits, in capitals as the tracker shows it. Existing files are overwritten without asking.
- With no Tunes and no Loose Phrases, nothing is written and the status line says so.
- The File list, titled AUDIO EXPORT, opens on the Project's folder each time. It lists folders only and exports into the folder on show.
- Audio Export is a row in the Export menu ([#185](https://github.com/adamico/pikutracker/issues/185)) and has no default key; it can be bound as `AudioExport` in `config.ron`. It was first planned as Ctrl+Shift+A, before the menu replaced every Export's own chord.
- Encoding happens in the App core, which hands the bytes to the shell as a `FileRequest` ([ADR 0014](0014-the-app-core-is-headless.md)). `vorbis_rs` gets a fixed stream serial, and its `stream-serial-rng` feature is off.
- `vorbis_rs` brings in C code, so every build target needs a C compiler. `THIRD_PARTY_LICENSES` gains the BSD-3-Clause notices for libogg, libvorbis, aoTuV, Lancer and `vorbis_rs`.
- aoTuV doesn't promise the same bytes on every platform. Tests decode the file and compare it with the Player's samples within a tolerance, and check length, rate, channel count and loop comments. They never compare encoded bytes. Vorbis spreads a sound's end across the block it falls in, at most 1024 samples at this rate, so tests check silence after a sound only from 1024 samples on.
