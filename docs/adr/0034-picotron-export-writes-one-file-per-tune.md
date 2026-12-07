# Picotron Export writes one music file per Tune

Picotron Export compiles the Project, not a Cart, into a Picotron Cart, as a second kind of Export beside Cart Export. A Picotron Cart can hold many music files, so the Project's Song is split into Tunes and each Tune is written to its own file. A Tune is found from the Song's marks with the rule [ADR 0016](0016-cart-import-finds-songs-by-flow-flags.md) used for songs: it starts at Song row 00 or after a Stop, a Loop back or an empty Song row, and runs until the next of those. We chose to derive Tunes rather than add a "Tune start" mark because the marks already say what PICO-8 can start and stop on its own, and [ADR 0023](0023-the-song-mirrors-the-carts-pattern-list.md) keeps the Song as one flat list. Picotron Export keeps the Project's structure wherever Picotron has an equivalent and makes no promise about sound, since Picotron's synth isn't PICO-8's.

## Considered Options

- **Convert a Cart to a Picotron Cart, without a Project.** Rejected: Cart Import followed by Picotron Export covers it, and the Project knows Phrases, Chains and Custom Instruments that the Cart's bytes have lost.
- **One Project, one music file.** Rejected: a Cart's music is several Tunes in one Pattern list, and Picotron loops and starts each file on its own.
- **A slot-level Claim inside each music file.** Rejected: the Project owns whole files, so a hash per file is enough.

## Consequences

- When a Loop back returns to a row before the start of its own Tune, the whole Song is one Tune and is written as one file.
- A Tune can have a Tune name, kept on its first Song row and set from the Song pane. When two Tunes merge, the first name survives. When a Tune splits, the second half has no name. A name stays on its Song row when rows move, as marks do ([ADR 0021](0021-moving-rows-leaves-the-song-loop-row.md)).
- Files are named `N_name.sfx`, or `N.sfx` for a Tune with no name, with N counting Tunes from 1 in Song order. Adding a Tune before others renumbers the files after it, and any code that loads them by name must be updated, as ADR 0023 already accepts for `music(n)`.
- The Project stores the Picotron Target's path relative to the `.ptrk`, as it does for the Target Cart ([ADR 0007](0007-project-is-a-standalone-file.md)), with the name and a hash of each file it last wrote. Export asks before overwriting a file whose hash no longer matches. It deletes files it wrote earlier that no longer match a Tune, if their hash still matches, and asks first otherwise.
- Only the text `.p64` form is read and written. `.p64.png` and `.p64.rom` are refused with a message.
- With no Picotron Target, Export offers to make a new Picotron Cart holding only Picotron's header, its empty folders and the music files, with no player code, for the reason [ADR 0015](0015-cart-bytes-are-read-and-written-as-pico8-stores-them.md) gives for the New Cart.
- What cannot be mapped does not stop the Export. Each loss goes in the Log as an item that jumps to where it is, and the status line gives the count ([ADR 0010](0010-messages-without-modal-boxes.md)).
- The writer targets one pinned Picotron version, the one the reference conversion was made with. Moving to a newer version is its own change.
- The test is a golden file: the Project Imported from the reference Cart, Exported, and compared after normalising with the hand-made conversion.
