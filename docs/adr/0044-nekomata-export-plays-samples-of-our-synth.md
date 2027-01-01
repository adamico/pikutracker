# Nekomata Export plays samples of our own synth, and promises how it sounds

Nekomata Export builds its instruments from samples our synth renders, instead of nekomata's Plaits models, and promises that a Tune sounds as it does in the tracker except for its listed Losses. This supersedes [ADR 0040](0040-nekomata-export-writes-each-chain-row-as-a-nekomata-row.md) on instruments and on making no promise about sound, and [ADR 0041](0041-nekomata-export-maps-what-adr-0040-left-open.md) on Custom Instruments, fades, arpeggios and Losses. The Song's rows, the tempo, the Phrase endings and the Tune list stay as those ADRs say.

Both ADRs were checked against nekomata 3.1.0-dev. nekomata 4.0.0 added sample parts, with loops and slices, so an instrument can now play PICO-8's exact wave. Measured in nekomata 4.4.0 against our own render, as the mean difference per third-octave band from 100 Hz to 8 kHz:

| | Plaits models | Samples |
|---|---|---|
| Triangle | 0.1 dB | 0.1 dB |
| Tilted saw, saw, square, pulse | 1.6 to 3.1 dB | 0.1 to 0.6 dB |
| Organ | 5.7 dB | 0.1 dB |
| Phaser | 8.4 dB | 0.4 dB |
| Noise | 19.4 dB | 1.7 dB |
| Waveform Instrument | 6.9 dB | under 0.1 dB |
| SFX Instrument | 15.3 dB | 0.5 dB |
| The website's `advent26` Tune | 7.9 dB | 0.6 dB |

**Built-in and Waveform Instruments** become a looping sample of the wave. The loop holds as many cycles as the wave needs to repeat: 128 for the phaser, whose second wave runs at 127/128. It is written at 256 frames a cycle and at the level our synth puts out, so the part plays it at `amp` and `volume` 1, and its rate makes C4 play PICO-8's pitch. Its envelope is 3 ms in and 3 ms out, the length of the synth's crossfade. BUZZ and DETUNE are rendered into it. DAMPEN is a low-pass filter on the part, so Phrases that differ only in DAMPEN share a sample. Each combination of an Instrument and filters gets its own instrument file, such as `song_saw_buzz`.

- The loop is the shortest that brings both waves back to their start. For the triangle that is 256 cycles with DETUNE 1 and 2 with DETUNE 2, for the phaser 128 and 64, and for the other waves 256 and 128. The saw with BUZZ needs 2, because its cycles alternate, and with DETUNE too it needs 512 and 256.
- A Waveform Instrument's loop holds 1 cycle, 200 with its own DETUNE 1 and 199 with DETUNE 2. Bass halves the sample's rate, so the same note plays an octave lower. Its sample has the same name as its instrument file, without the Phrase's DAMPEN. Measured with Bass, DETUNE and DAMPEN, it stays within 0.3 dB of the tracker.
- DAMPEN 1 is a cutoff of 0.82 and DAMPEN 2 one of 0.69, both with no resonance. Over the seven Built-in Instruments other than noise they are 0.35 dB and 0.43 dB from the tracker, and nearby cutoffs are no closer without changing the level more.
- Saw phrases measured 1.8 dB with BUZZ, 1.4 dB with DETUNE and about 3 dB with both. The tracker starts counting BUZZ's alternate cycles again at each Tick, and its second wave starts each note wherever it has got to, which a loop can't follow.
- A filter that doesn't change an Instrument's sound makes no other file. BUZZ and DETUNE do nothing to noise or to a Custom Instrument, NOIZ does nothing to any Instrument but noise, and a Phrase's DAMPEN does nothing to a Custom Instrument whose own is as high.
- An instrument file is kept once it exists, so its name changes with everything it says. An SFX Instrument's name ends in `_sfx`, because its file plays slices, and the DAMPEN that is heard is in the name, whether it is the Phrase's or the Custom Instrument's own, as in `song_inst9_bass_sfx_dampen2`. Editing a Custom Instrument's wave, notes, Bass, DETUNE or loop changes only its sample.

**Noise** is a looping sample too, 10 seconds long at C4, so its repeat takes at least a second at PICO-8's highest pitch. It is written at 44 100 Hz, so low notes keep their high frequencies. Playing it faster makes it brighter, as in the tracker, but not louder, and nothing in nekomata makes a level follow pitch. So the sample plays at the level of pitch 63, the loudest, and each Step's volume is lowered to the level its own pitch has in our synth. A pitch above 63 plays at the level of 63. A drop on noise gets quieter as it falls, in each of its nekomata steps. A slide on noise has the level of its own pitch at once.

- nekomata transposes notes and not volumes, so a Phrase with noise is written once per transpose it is played at, named like the chain, as in `p0a_p12`. Other Phrases are still written once. When that name is longer than nekomata's 8 characters, the copy is named `x1`, `x2`, … as ADR 0041 does for chains.
- A slide on noise takes its target's level at once.
- An arpeggio on noise is always written as notes, as below, because one `ARP` can't change the level from pitch to pitch. Each note has the level of its own pitch.
- DAMPEN filters noise on the part like any other Built-in Instrument, and the Step volumes stay the same.
- The sample's peaks would clip at full level, so it is written at a quarter of it and played at `amp` 4.

**SFX Instruments and NOIZ** change with time or pitch in ways a resampled loop can't follow, so each becomes one sample of 88 slices, one per semitone from C0, where nekomata picks the slice from the note. Slices are filled from the lowest to the highest pitch the Project plays, transposes included, and the others are silent. A slice lasts as long as the longest note the Project holds on that Instrument, with the Instrument's loop written out. The slice count is fixed and the loop is written out so that a kept instrument file still fits a sample that a later Export rewrites.

- An SFX Instrument without a loop ends by itself, so its slices stop there when the longest note is longer. What follows would be silent. Every slice also holds the 64 samples of the synth's crossfade, which play while the note is released.
- nekomata cuts a sample into slices of equal length, so a silent slice takes as much space as a filled one. A sample takes 88 × 2 bytes × 22 050, or 3.9 MB, per second of its longest note: 0.8 MB for a pluck of 24 Ticks, 16.5 MB for a looping Instrument held through 32 Steps at Speed 16, and 263 MB for 32 Steps at Speed 255. There is no limit, because a shorter slice would end the note early.
- The Instrument's own NOIZ, BUZZ and DETUNE are rendered into the slices. Its DAMPEN is the part's filter, as for the other Instruments.
- The tracker starts an SFX Instrument again on a new pitch, a fade in, a drop that keeps the pitch, each repeat of a Phrase loop, and the first Step after an Instrument without a loop has ended. There the Export writes a note instead of a tie. nekomata plays the same step on every pass, so where the first pass and the repeats of a loop differ, the steps that only the repeats play are written after the Phrase's end. The first pass hops to them, and they hop back into the loop where both are the same again. A note held into a loop then goes on in the first pass and starts again on each repeat. It costs one nekomata step, or more when the note has a place of its own. Measured: 0.6 dB.
- `HOP` has to reach those steps, so such a Phrase is split in 7 at most when its loop ends at Step 32, and an arpeggio above Speed 28 is then out of reach. A cut copy never repeats, so it has none.
- An arpeggio is always written as plain notes, because nekomata keeps the old slice through an `ARP` or a `PSL`. Each note starts with `STA` at the place the Instrument has reached, or at the slice's start where the tracker starts the Instrument again. Measured: 0.4 dB, and 0.5 dB when the Instrument goes on across Steps.
- Where the tracker goes on but nekomata needs a new note, after a vibrato or on a drop to another pitch, `STA` starts it at the same place in its slice. `STA` counts in 255ths of a slice, so a note's place strays by up to a Tick when the longest note lasts 510 Ticks. A Step whose place is further off than that is a Loss: beside a note of 4,096 Ticks an arpeggio measured 3.0 dB. Beside one of 512 it was 0.5 dB.
- A note whose pitch is above 63 or below -24 once transposed has no slice. It is silent and a Loss.
- A Custom Instrument that the Project doesn't define is silent in the tracker, so its Steps are rests and it gets no file or sample. Neither does an Instrument that only silent Phrases name: nekomata wants an instrument for every phrase, so a silent one names another that the Project plays.
- Noise with NOIZ has the same level at every pitch in the tracker, so its Steps keep their volumes and its Phrases are written once for all transposes.
- NOIZ holds each level for a time set by the Step's own pitch, whatever its effect. So vibrato, drops and arpeggios on it are not written, and aren't Losses. A slide to another pitch is a new note, as on an SFX Instrument, but not a Loss: the tracker doesn't glide there either, and the Log lists only what was really lost. A fade or a drop on the same pitch goes on with the same noise. Each repeat of a Phrase loop starts the slice again, so that a slice has an end, and the first pass holds the note into the loop, as above.
- Noise with NOIZ measured 2.0 dB over 16 Ticks, 1.9 dB with DAMPEN 2, and 2.8 dB with effects over 4 Ticks. Plain noise measures 1.7, 2.6 and 3.0 dB.
- SFX Instruments measured against the tracker: 0.4 dB, 0.6 dB with a loop, 0.6 dB with DAMPEN 2, and 0.8 dB with vibrato.

**Steps split only where they must.** A Step stays one nekomata step, unless its Phrase holds a fade, a slide to another volume, a drop on a Built-in Instrument, or an arpeggio that one `ARP` can't play. That Phrase is written with several nekomata steps per Step, at a faster `steps_per_beat`: a fade or a slide is a run of ties at changing volumes, a drop is a run of ties with a bend each, and an arpeggio is a run of notes joined by `PSL01`, which moves the pitch without a new attack. Its Phrase loop and any cut are counted in the smaller steps.

- The split is at most 8 for a fade, a slide or a drop, and never more than the Phrase's Speed, so no nekomata step is shorter than a Tick. The last Step a loop can start on is 31, so its `HOP` target is at most 248, and `HOP` reaches 254. Measured on fades at Speeds 24 and 32, the level strayed by 0.5 dB with 8 and by 2 to 3 dB with 4.
- A nekomata step has the mean volume the tracker reaches in it. At Speed 1 a Step has one volume and one pitch, so its Phrase isn't split.
- The tracker moves the volume across a slide, from the Step before it, and down to nothing for a slide to volume 0. Measured on slides to other volumes: 0.7 dB, against 3.4 dB with one volume per Step, and 0.5 dB against 3.5 dB on a held SFX Instrument. A slide that keeps its volume needs no split.
- `PBN` falls evenly in semitones and PICO-8 in Hz. So each nekomata step of a drop has its own `PBN`, which brings the bend to 12 × log2(1 − progress) at the step's end, and to 48 semitones at most, `PBN`'s own limit. Measured: 1.3 dB, against 3.3 dB for one `PBN`.
- A `PSL` glides from the pitch that sounds, which a drop has bent far down. So a drop lets go of its note one nekomata tick early, with `OFF`, when a slide follows. The slide then glides from the drop's own pitch, as in the tracker. Measured: 0.5 dB, against 5.7 dB.
- After a rest, `PSL` glides from the last note heard, where the tracker glides from the pitch stored in the silent Step. On a Phrase's first Step the tracker glides from C4, and `PSL` from the note before it, if any. Those slides end on the right pitch, and measured 2.4 to 3.4 dB. They are in the manual and not in the Log.
- `PVB` and `ARC` rates are single digits, so some splits would change the speed of a vibrato or an arpeggio. The Export takes the split with the least timing error, and the largest of those that are equal. A vibrato within a twelfth of its rate counts as exact. So a Phrase at Speed 16 is split in 8, but in 5 when it also holds a vibrato. At Speed 2, a fade beside a vibrato is split in 2 although the vibrato is then half as fast again: that measured 1.1 dB, against 1.6 dB with the fade at one volume.
- One `ARP` plays an arpeggio exactly when it isn't on noise or an SFX Instrument, `ARP` holds the pitches, a whole number of nekomata ticks from 1 to 15 fits the Ticks per pitch, and every repeat of the Phrase loop starts in phase. At Speed 8 or 16 a fast arpeggio needs 1.5 nekomata ticks per pitch, so its Phrase is split in 2, where `ARP` takes 3. Rounding to 2 measured 3.8 dB at Speed 16, against 0.3 dB.
- Any other arpeggio is written as notes. Each change of pitch is a `PSL01` note, or a plain one on an SFX Instrument, with a `DEL` when it falls inside a nekomata step, and the Phrase loop's first Step always names its pitch. A change within a quarter of a Tick counts as exact. Without a fade, the Phrase gets the smallest split that is exact. Measured at Speeds 11 to 64: 0.4 dB, against 6 dB for plain notes.
- A nekomata step holds one change of pitch, so an arpeggio above Speed 32 can need a split of more than 8. It gets one unless a `HOP` target would pass 254, or the Phrase also holds a slide on a Built-in or Waveform Instrument, which would pass `PSLFF` above Speed 168. Then the arpeggio is a Loss, and its Steps play at their own pitches.
- A cut copy of a split Phrase is named by its whole nekomata steps, as in `p0a_c76`. It then hops to the next nekomata step, which the row's end cuts, so it plays up to the row's last Tick without making the row longer. Other cut copies still end in silence, as ADR 0041 says.
- A tie holds whatever played before it, and at the start of a Phrase loop that is the loop's last Step on every repeat. So the repeats are worked out from how the loop ends: after a rest, another pitch, vibrato or a drop the note is struck again, and a slide moves from the loop's last volume. Where that differs from the first pass, the steps only the repeats play are written after the Phrase's end, as above. When only the held volume differs, the tie names its volume and no step is added. Measured: 0.3 to 0.4 dB, where a loop ending on a rest fell silent and one ending on another note measured 4.8 dB.

**Losses.** These are no longer Losses: Custom Instrument stand-ins, NOIZ, BUZZ, DETUNE, DAMPEN, and arpeggios, except the few below. These are:

- REVERB, on a Custom Instrument, or on a Phrase where it is heard. The tracker doesn't play a Phrase's REVERB on a Custom Instrument, only in the silence after one. So the Export plays the Phrase through our synth, with the Custom Instruments' own REVERB off, and lists the Loss only if an echo sounds. It plays the Phrase alone, so the echo of the row before isn't counted. nekomata's delay comes close, but it is set once for the whole game in `sends.lua`, which belongs to the game. The Export never writes that file.
- A slide into a note on an SFX Instrument. nekomata glides on the voice already playing and doesn't start the new note's slice, so the note can be silent. It is written as a new note at its own pitch, from the start of its slice. An early measurement gave 5.0 dB, against 7.4 dB for the glide, and the right level in every Step. The release script gives 5.4 dB for the new note. A slide that keeps the pitch holds the note and is no Loss. A slide on a Phrase's first Step glides from C4 in the tracker, so it is one unless its note is C4. In a looping Loose Phrase the repeats count too.
- A note that has to start inside a slice too long for `STA` to place it, as above.
- A note on a sliced sample transposed past its slices, as above. It is listed at the Step that goes too far, counting only the pitches of an arpeggio that its Ticks reach.
- A slide to another volume on the first Step of a looping Loose Phrase, on any Instrument. nekomata starts the whole song again on each repeat, so the slide can't move from the loop's last volume.
- An arpeggio above Speed 28 that would need too large a split, as above.
- Suffixed Tunes and looping Loose Phrases that replay their lead-in, as before.

**Files.** Samples go in the game's `sfx/` folder with the Project's prefix and, like songs, are rewritten by every Export. Instrument files are still written only when missing, so edits made in nekomata survive. There is no migration: instrument files from earlier Exports keep their Plaits sound until they are deleted.

**Version.** The exported files need nekomata 4.0 or later. The Export writes no Plaits fallback, and the manual and the changelog say which version is needed.

**Checking the promise.** `scripts/measure-nekomata-export.sh`, run before a release, exports test Projects, bounces them with `nekomata bounce --song` (nekomata 4.3 or later), and fails when one is further from our render than its limit. CI keeps checking the structure of the files, as it does now, because building nekomata takes minutes.

- A window lasts 16 Ticks for steady notes and whole Tunes, and 4 Ticks for effects and SFX Instruments. In each window, a band more than 30 dB below the tracker's loudest band counts as if it were at that floor.
- Near-silent windows: no band counts as quieter than 40 dB below the loudest band the Project reaches in the tracker. A window where both sides stay below that is left out. So a faded tail or a rest doesn't drown the rest of the Project, but a sound that nekomata adds where the tracker is silent still counts. Leaving out every window where the tracker is near-silent would miss it. Moving the floor to 30 or 60 dB changes `advent26` by 0.2 dB at most, and the drops by 0.5 dB.
- The level is the median over the windows where the tracker isn't near-silent, because the phaser's two waves drift in and out of step.
- A limit starts 0.2 dB above what was measured, for the bands and for the level. The limits are in `crates/pikutracker-core/tests/nekomata_fidelity/limits.rs`.
- Noise differs by 1.7 dB over 16 Ticks and by 3.0 dB over 4, steady notes included, because two stretches of noise are never alike. So the arpeggio on noise, at 3.1 dB, is as close as a steady note.
- REVERB has a limit although it is a Loss, so that it doesn't get further away.

## Considered Options

- **Plaits models, tuned better.** Rejected: levels could be fixed, but not the waves. Every timbre control would stay live in nekomata's instrument editor, which was ADR 0040's reason for them. A sample part keeps the filter, envelope and sends.
- **Each Tune as one recording.** Rejected: Audio Export already does it, and nothing stays editable.
- **Split every Step.** Rejected: every Phrase would be longer in nekomata's editor, with step numbers that no longer match the tracker's, for Phrases that gain nothing.
- **REVERB as a second, delayed part.** Rejected: it plays one echo where PICO-8 feeds the echo back. It measured 2.4 dB, against 0.9 dB for the delay and 2.7 dB for the Plaits instrument with no echo.
- **Slides on SFX Instruments recorded as extra slices.** Rejected: bulkier, and harder to edit in nekomata.
- **Change nekomata to fit.** Not for now. A feature is worth proposing there only if any nekomata game would use it.

## Consequences

- A note added in nekomata on a sliced instrument is silent if its pitch is outside the range the Project played.
- A sliced sample grows with its longest note: about 1 MB at a quarter of a second, whatever the number of pitches played.
- Phrases that hold a fade, a slide to another volume, a drop, or an arpeggio one `ARP` can't play exactly, no longer have the tracker's step numbers.
- A looping Phrase whose repeats start differently from its first pass has a few more nekomata steps after its last Step.
- A Custom Instrument that changes between a wave and an SFX Instrument, or whose DAMPEN changes, gets a new instrument file. The old one stays in the game until it is deleted. A Custom Instrument named like such an ending, such as `SFX`, can meet a kept file of its earlier self.
