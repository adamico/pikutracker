# Nekomata Export: the mapping rules and Losses that ADR 0040 left open
_Partly superseded by [ADR 0044](0044-nekomata-export-plays-samples-of-our-synth.md): Custom Instruments, fades, arpeggios and most filters are now carried over, so the Losses are fewer._

This ADR records the rules Nekomata Export follows where [ADR 0040](0040-nekomata-export-writes-each-chain-row-as-a-nekomata-row.md) said nothing, and the places where it differs from ADR 0040. It partly supersedes ADR 0040 on the name and length of cut copies, the tick rate and the Losses, and amends [ADR 0009](0009-config-is-hand-edited-and-state-is-app-written.md), since `state.ron` now also holds a Nekomata Export folder for each Project.

**Cut copies.** A looping Phrase longer than its Chain row is written for that row as a copy cut to the whole Steps that fit the row, named `p0a_c<Steps>` (for example `p0a_c6`), so cuts of different lengths get different names. ADR 0040's `p0a_cut` could only name one of them. A cut copy ends in `HOPFF`, which fills any part of a Step that is left with silence, so the row is never made longer. When even the first Step outlasts the row, the copy is that one Step, written to last exactly the row's Ticks and named `p0a_t<Ticks>`. A cut copy is not a Loss. A transposed cut copy whose chain name would be longer than nekomata's 8 characters gets the chain name `x1`, `x2`, … in the order the Song first plays it.

**Tempo.** A Tick lasts 183/22050 of a second, PICO-8's exact rate of about 120.49 Ticks a second, not the 120.47 that ADR 0040 quotes. The Song's most common Speed is the one that plays the most Steps across the Song. Every Chain row it is played in counts, so a Chain played by two Song rows counts twice. A Phrase without a loop counts its length. A looping Phrase counts every Step that starts in its Chain row: fewer when the row cuts it short, more when it repeats. A tie goes to the lower Speed. A Loose Phrase's song uses the Phrase's own Speed.

**Phrase endings and commands.** The `HOP` or `HOPFF` that ends a Phrase goes in `cmd3`, on the last Step written, whether that is a note, a tie or a rest. The effect goes in `cmd`, and the `ARC` of an arpeggio in `cmd2`, so neither ever replaces the `HOP`. Effects map as follows:

- A slide becomes `PSL06`, a glide over the whole nekomata step. A slide onto the held pitch and instrument becomes a tie.
- A vibrato becomes `PVB{x}2`: depth 2/8 of a semitone for PICO-8's ±0.27, and the rate x that gives PICO-8's 16-Tick cycle (`round(2·Speed/3)`, clamped to 1–F, so above Speed 22 the vibrato is slower than PICO-8's).
- A drop becomes `PBNC0`, so the pitch is an octave down halfway through the nekomata step. Nothing is written on a Custom Instrument, since PICO-8 doesn't drop one.
- A fade in or fade out becomes a Step at the volume the fade reaches halfway through, since nekomata has no fade within one step. This is not a Loss.
- An arpeggio run that one `ARP` can play becomes `ARP{x}{y}` on the pitch PICO-8 sounds at the run's first Step, with `ARC2r` (up and down, `r` nekomata ticks per pitch) and ties for the rest of the run. Any other arpeggio is written as plain Steps at their own pitches and is a Loss.

**Custom Instruments.** Each Custom Instrument becomes a stand-in built like its nearest Built-in Instrument. For a Waveform Instrument that is the Built-in shape, from triangle to organ, whose 64-sample cycle correlates best with the wave over all of its shifts, after both are centred. A tie goes to the lower number, and a flat wave gets triangle. Noise and phaser are never chosen. For an SFX Instrument it is the instrument of its first sounding Step, or triangle. A Custom Instrument the Project doesn't define also gets triangle.

**Loose Phrases.** The single row of a looping Loose Phrase's song carries `loop_back`, so the sound keeps playing until the game stops it, as a looping SFX does. Each `loop_back` restarts the row from Step 0, so a Phrase loop that starts after Step 0 replays its lead-in on every repeat. That is a Loss. An exact copy would need a second row, and the Loose Phrase's song would no longer be one row long.

**Tune list.** An unnamed Tune is listed as `tune01`, `tune02`, …, counted from 1 like the Tune numbers the tracker shows. When two Tunes would get the same key, because they share a Tune name or a name equals another Tune's `tuneNN`, the first in Song order keeps it. Each later one gets `_2`, `_3`, …, skipping keys already given and any key that another Tune is named. So Tunes named `boss`, `boss` and `boss_2` are listed as `boss`, `boss_3` and `boss_2`. Each suffixed Tune is a Loss. The Export still writes everything.

**Losses.** A Nekomata Export lists:

- each filter of a Phrase as its own Loss, where Picotron and C64 Export give one Loss per Phrase;
- each Custom Instrument stand-in;
- each arpeggio run that one `ARP` cannot play;
- an arpeggio run that carries over a Phrase loop's first Step, where the repeats would not start in phase with PICO-8's. They start in phase only when the `ARC` rate is exact, the run reaches the Phrase's end, and the loop lasts a whole number of arpeggio cycles;
- each suffixed Tune;
- each looping Loose Phrase that replays its lead-in.

The done message always gives the count, as `EXPORTED TO GAME: 0 LOSSES.`, so the user can tell that nothing was lost. Picotron and C64 Export leave the count out when it is 0.

**Folder.** The nekomata project folder is remembered in `state.ron` for each Project, keyed by the path the Project was opened from, once it has passed the `main.lua` check. An untitled Project has no key, so it is asked for a folder every time. `NekomataExportTo`, an action with no default key like `NekomataExport`, always opens the File list, so a user can pick another folder.

## Considered Options

- **Keep `p0a_cut`.** Rejected: one Phrase can be cut to different lengths in different rows.
- **Cut a looping Phrase to at least one whole Step.** Rejected: when the row is shorter than one Step, that copy makes the nekomata row longer than its Chain row.
- **Two rows for a looping Loose Phrase**, the lead-in and then a looping copy of its loop. Rejected: the song would no longer be one row long.
- **Count the most common Speed once per Phrase placed.** Rejected: a long Phrase would weigh no more than a short one.
- **Refuse duplicate Tune names.** Rejected: an Export should not fail over a name. The suffix and its Loss tell the user what changed.

## Consequences

- A game plays a looping Loose Phrase whose loop starts after Step 0 with its lead-in on every repeat, and the Log says so.
- The arpeggio, vibrato and slide mappings are approximations. Checked by ear in nekomata for [#212](https://github.com/adamico/pikutracker/issues/212): they sound like the tracker's effects apart from small differences.
- `state.ron` grows a `nekomata_folders` map, which is left out when it is empty, so older files still read and `STATE_VERSION` stays 1.
