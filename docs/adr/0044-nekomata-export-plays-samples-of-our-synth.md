# Nekomata Export plays samples of our own synth, and promises how it sounds

Nekomata Export builds its instruments from samples our synth renders, instead of nekomata's Plaits models, and promises that a Tune sounds as it does in the tracker except for its listed Losses. This supersedes [ADR 0040](0040-nekomata-export-writes-each-chain-row-as-a-nekomata-row.md) on instruments and on making no promise about sound, and [ADR 0041](0041-nekomata-export-maps-what-adr-0040-left-open.md) on Custom Instruments, fades, arpeggios and Losses. The Song's rows, the tempo, the Phrase endings and the Tune list stay as those ADRs say.

Both ADRs were checked against nekomata 3.1.0-dev. nekomata 4.0.0 added sample parts, with loops and slices, so an instrument can now play PICO-8's exact wave. Measured in nekomata 4.4.0 against our own render, as the mean difference per third-octave band from 100 Hz to 8 kHz:

| | Plaits models | Samples |
|---|---|---|
| Triangle | 0.1 dB | 0.1 dB |
| Tilted saw, saw, square, pulse | 1.6 to 3.1 dB | 0.1 to 0.6 dB |
| Organ | 5.7 dB | 0.1 dB |
| Phaser | 8.4 dB | 0.4 dB |
| Noise | 19.4 dB | 3.7 dB |
| Waveform Instrument | 6.9 dB | under 0.1 dB |
| SFX Instrument | 15.3 dB | 0.5 dB |
| The website's `advent26` Tune | 7.9 dB | 1.5 dB |

**Built-in and Waveform Instruments** become a looping sample of the wave. The loop holds as many cycles as the wave needs to repeat: 128 for the phaser, whose second wave runs at 127/128. It is written at 256 frames a cycle and at the level our synth puts out, so the part plays it at `amp` and `volume` 1, and its rate makes C4 play PICO-8's pitch. Its envelope is 3 ms in and 3 ms out, the length of the synth's crossfade. BUZZ and DETUNE are rendered into it. DAMPEN is a low-pass filter on the part. Each combination of an Instrument and filters gets its own instrument file, such as `song_saw_buzz`.

**SFX Instruments and NOIZ** change with time or pitch in ways a resampled loop can't follow, so each becomes one sample of 88 slices, one per semitone from C0, where nekomata picks the slice from the note. Slices are filled from the lowest to the highest pitch the Project plays, transposes included, and the others are silent. A slice lasts as long as the longest note the Project holds on that Instrument, with the Instrument's loop written out. The slice count is fixed and the loop is written out so that a kept instrument file still fits a sample that a later Export rewrites.

**Steps split only where they must.** A Step stays one nekomata step, unless its Phrase holds a fade or an arpeggio that one `ARP` can't play. That Phrase is written with several nekomata steps per Step, at a faster `steps_per_beat`: a fade is a run of ties at changing volumes, and an arpeggio is a run of notes joined by `PSL01`, which moves the pitch without a new attack. Its Phrase loop and any cut are counted in the smaller steps.

- The split is at most 8 for a fade, and never more than the Phrase's Speed, so no nekomata step is shorter than a Tick. The last Step a loop can start on is 31, so its `HOP` target is at most 248, and `HOP` reaches 254. Measured on fades at Speeds 24 and 32, the level strayed by 0.5 dB with 8 and by 2 to 3 dB with 4.
- A fade's nekomata step has the mean volume the tracker reaches in it. At Speed 1 a fade has one volume, so its Phrase isn't split.
- `PVB` and `ARC` rates are single digits, so some splits would change the speed of a vibrato or an arpeggio. The Export takes the split with the least timing error, and the largest of those that are equal. A vibrato within a twelfth of its rate counts as exact. So a Phrase at Speed 16 is split in 8, but in 5 when it also holds a vibrato. At Speed 2, a fade beside a vibrato is split in 2 although the vibrato is then half as fast again: that measured 1.1 dB, against 1.6 dB with the fade at one volume.
- One `ARP` plays an arpeggio exactly when it holds the pitches, a whole number of nekomata ticks from 1 to 15 fits the Ticks per pitch, and every repeat of the Phrase loop starts in phase. At Speed 8 or 16 a fast arpeggio needs 1.5 nekomata ticks per pitch, so its Phrase is split in 2, where `ARP` takes 3. Rounding to 2 measured 3.8 dB at Speed 16, against 0.3 dB.
- Any other arpeggio is written as notes. Each change of pitch is a `PSL01` note, with a `DEL` when it falls inside a nekomata step, and the Phrase loop's first Step always names its pitch. A change within a quarter of a Tick counts as exact. Without a fade, the Phrase gets the smallest split that is exact. Measured at Speeds 11 to 64: 0.4 dB, against 6 dB for plain notes.
- A nekomata step holds one change of pitch, so an arpeggio above Speed 32 can need a split of more than 8. It gets one unless the loop's `HOP` target would pass 254, a cut copy's name would pass 999 steps, or a slide would pass `PSLFF`. Then the arpeggio is a Loss, and its Steps play at their own pitches.
- A cut copy of a split Phrase is named by its whole nekomata steps, as in `p0a_c76`. It then hops to the next nekomata step, which the row's end cuts, so it plays up to the row's last Tick without making the row longer. Other cut copies still end in silence, as ADR 0041 says.
- A tie that starts the Phrase loop of a split Phrase names its volume, since a fade may end the loop.

**Losses.** These are no longer Losses: Custom Instrument stand-ins, NOIZ, BUZZ, DETUNE, DAMPEN, and arpeggios, except the few below. These are:

- REVERB. nekomata's delay comes close, but it is set once for the whole game in `sends.lua`, which belongs to the game. The Export never writes that file.
- A slide into a note on an SFX Instrument. nekomata glides on the voice already playing and doesn't start the new note's slice, so the note can be silent. It is written as a new note at its own pitch.
- An arpeggio above Speed 32 that would need too large a split, as above.
- Suffixed Tunes and looping Loose Phrases that replay their lead-in, as before.

**Files.** Samples go in the game's `sfx/` folder with the Project's prefix and, like songs, are rewritten by every Export. Instrument files are still written only when missing, so edits made in nekomata survive. There is no migration: instrument files from earlier Exports keep their Plaits sound until they are deleted.

**Version.** The exported files need nekomata 4.0 or later. The Export writes no Plaits fallback, and the manual and the changelog say which version is needed.

**Checking the promise.** A script, run before a release, exports test Projects, bounces them with `nekomata bounce --song` (nekomata 4.3 or later), and fails when one is further from our render than its limit. The limits are set when the script is written. CI keeps checking the structure of the files, as it does now, because building nekomata takes minutes.

## Considered Options

- **Plaits models, tuned better.** Rejected: levels could be fixed, but not the waves. Every timbre control would stay live in nekomata's instrument editor, which was ADR 0040's reason for them. A sample part keeps the filter, envelope and sends.
- **Each Tune as one recording.** Rejected: Audio Export already does it, and nothing stays editable.
- **Split every Step.** Rejected: every Phrase would be longer in nekomata's editor, with step numbers that no longer match the tracker's, for Phrases that gain nothing.
- **REVERB as a second, delayed part.** Rejected: it plays one echo where PICO-8 feeds the echo back. It measured 2.4 dB, against 0.9 dB for the delay and 2.7 dB for the Plaits instrument with no echo.
- **Slides on SFX Instruments recorded as extra slices.** Rejected: bulkier, and harder to edit in nekomata.
- **Change nekomata to fit.** Not for now. A feature is worth proposing there only if any nekomata game would use it.

## Consequences

- A note added in nekomata on a sliced instrument is silent if its pitch is outside the range the Project played.
- A sliced sample grows with its longest note: about 1 MB at a quarter of a second.
- Phrases that hold a fade, or an arpeggio one `ARP` can't play exactly, no longer have the tracker's step numbers.
- Not measured yet: a slide written as a new note, DAMPEN and DETUNE on Custom Instruments, and arpeggios on SFX Instruments. Any that can't be carried over becomes a Loss.
