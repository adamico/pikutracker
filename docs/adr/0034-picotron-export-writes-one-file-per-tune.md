# Picotron Export writes one music file per Tune

Picotron Export compiles the Project, not a Cart, into a Picotron Cart, as a second kind of Export beside Cart Export. A Picotron Cart can hold many music files, so the Project's Song is split into Tunes and each Tune is written to its own file. A Tune is found from the Song's marks with the rule [ADR 0016](0016-cart-import-finds-songs-by-flow-flags.md) used for songs: it starts at Song row 00 or after a Stop, a Loop back or an empty Song row, and runs until the next of those. We chose to derive Tunes rather than add a "Tune start" mark because the marks already say what PICO-8 can start and stop on its own, and [ADR 0023](0023-the-song-mirrors-the-carts-pattern-list.md) keeps the Song as one flat list. Picotron Export keeps the Project's structure wherever Picotron has an equivalent and makes no promise about sound, since Picotron's synth isn't PICO-8's.

Each Tune is compiled by Cart Export's own compiler, in memory and with no Claim, and the resulting SFX and Patterns are translated field by field into Picotron tracks and patterns. Picotron 0.2.2b shares PICO-8's Tick (about 1/120 s), its rule that a pattern lasts as long as its left-most non-looping track, its flow flags, and effects 1 to 7, which its manual says behave as PICO-8's when the parameter is 0. So the timing fixes of [ADR 0005](0005-chain-rows-play-in-lockstep.md), the pitch checks of [ADR 0008](0008-export-refuses-out-of-range-pitches-it-would-hear.md) and the instrument slots of [ADR 0004](0004-custom-instruments-assigned-at-export.md) stay in one place. A second compiler aimed at Picotron could use its 64-row tracks and 8 channels, but it would repeat timing rules that were checked on real PICO-8.

## Considered Options

- **Convert a Cart to a Picotron Cart, without a Project.** Rejected: Cart Import followed by Picotron Export covers it, and the Project knows Phrases, Chains and Custom Instruments that the Cart's bytes have lost.
- **One Project, one music file.** Rejected: a Cart's music is several Tunes in one Pattern list, and Picotron loops and starts each file on its own.
- **A second compiler aimed at Picotron.** Rejected, as above.
- **A slot-level Claim inside each music file.** Rejected: the Project owns whole files, so a hash per file is enough.

## Consequences

- When a Loop back returns to a row before the start of its own Tune, the whole Song is one Tune and is written as one file.
- A Tune can have a Tune name, kept on its first Song row and set from the Song pane. When two Tunes merge, the first name survives. When a Tune splits, the second half has no name. A name stays on its Song row when rows move, as marks do ([ADR 0021](0021-moving-rows-leaves-the-song-loop-row.md)).
- Files are named `N_name.sfx`, or `N.sfx` for a Tune with no name, with N counting Tunes from 1 in Song order. Adding a Tune before others renumbers the files after it, and any code that loads them by name must be updated, as ADR 0023 already accepts for `music(n)`.
- The Project stores the Picotron Target's path relative to the `.ptrk`, as it does for the Target Cart ([ADR 0007](0007-project-is-a-standalone-file.md)), with the name and a hash of each file it last wrote. Export asks before overwriting a file whose hash no longer matches. It deletes files it wrote earlier that no longer match a Tune, if their hash still matches, and asks first otherwise.
- Only the text `.p64` form is read and written. `.p64.png` and `.p64.rom` are refused with a message.
- With no Picotron Target, Export offers to make a new Picotron Cart holding only Picotron's header, its empty folders and the music files, with no player code, for the reason [ADR 0015](0015-cart-bytes-are-read-and-written-as-pico8-stores-them.md) gives for the New Cart.
- What cannot be mapped does not stop the Export. Each loss goes in the Log as an item that jumps to where it is, and the status line gives the count ([ADR 0010](0010-messages-without-modal-boxes.md)).
- The writer targets Picotron 0.2.2b. Moving to a newer version is its own change.
- Each SFX becomes one track with the same Speed, length and loop, never doubled to 64 rows. Each Pattern becomes one pattern with the same flow flags, its 4 channels on Picotron's channels 0 to 3, and channels 4 to 7 left off.
- A note's pitch goes up by 24, which keeps its frequency, and its volume is multiplied by 8. Effects 1 to 7 become `s v - < > a b` with parameter 0, even where a hand conversion would bake an effect into an instrument, such as a drop into a kick. Picotron's manual promises PICO-8's behaviour for these, so a difference in sound is Picotron's to fix. A silent Step becomes volume 0 with pitch and instrument left unset, because an unset volume in Picotron keeps the previous note sounding.
- Every music file carries its own instruments, as Picotron has no way to share them. Slots 0 to 7 hold the 8 Built-in Instruments, rebuilt from PICO-8's own waveforms as the synth renders them, not copied from instruments others have made. Custom Instrument 8 + k becomes a placeholder in slot 8 + k, a copy of the triangle named after it, and each one used is a loss.
- NOIZ, BUZZ, DETUNE, REVERB and DAMPEN are dropped and listed as losses, once per Phrase, since Picotron shapes sound in its instruments.
- The reference conversion is an arrangement, made by ear, so it is not a golden file. Small Projects are golden-tested one rule at a time, and the reference Cart's most mechanical Tune is checked by note timeline only: the same onsets, pitches and total Ticks.
- Picotron Export is its own command with its own key in both Presets, and Cart Export is unchanged. With no Picotron Target, it opens the File list to pick a Picotron Cart or name a new one.
- Picotron Export refuses whatever Cart Export refuses, with the same Log items, though Picotron could hold more pitches and tracks. What exports to Picotron also exports to PICO-8.
