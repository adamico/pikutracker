# Nekomata Export writes each Chain row as a nekomata row, and the Song as one Nekomata song
_Partly superseded by [ADR 0041](0041-nekomata-export-maps-what-adr-0040-left-open.md): a cut copy is named after its length (`p0a_c6`, or `p0a_t<Ticks>` when one Step outlasts the row) and never makes the row longer, a Tick lasts exactly 183/22050 s, and Nekomata Export lists more kinds of Loss._

Nekomata Export compiles the Project into Lua song files for the nekomata game engine (`songs/<name>.lua`, read by nekomata's `song.compile`), as a fifth kind of Export beside Cart, Picotron, C64 and Audio Export. It supersedes [ADR 0039](0039-nekomata-export-writes-one-nekomata-song-per-tune.md), written a day before nekomata's ADR 0036 ([nekomata#435](https://github.com/nekomata-engine/nekomata/pull/435)) made nekomata's song rows play in step, as PICO-8's Patterns do, and gave them loop start, loop back and stop markers with the same rule as our Song row marks. Like Picotron Export ([ADR 0034](0034-picotron-export-writes-one-file-per-tune.md)) and C64 Export ([ADR 0036](0036-c64-export-writes-a-goattracker-song.md)), it lists what it cannot carry over as Losses and makes no promise about sound. nekomata is not changed to fit it.

We chose an export here over an import in nekomata because pikutracker already has the machinery an Export needs (Tunes, Losses, the Log), it is the only side that fully understands its own Project, and nekomata's song format is plain Lua data that its song editor opens. An import would tie the engine to pikutracker's Project format, which nekomata's ADR 0013 refuses.

**Each Chain row becomes one nekomata row**, as Cart Export makes each Chain row one Pattern ([ADR 0005](0005-chain-rows-play-in-lockstep.md)). nekomata keeps tracks in step only at its rows, not at the entries of a chain, so keeping our Chains as nekomata chains would let Chain rows whose Phrases differ in length drift apart within a row. Instead each cell of a nekomata row is a chain of one entry: the Phrase, with its transpose. Phrases are written as composed and keep their numbers (`p0a`). A Phrase loop becomes a `HOP` to its loop Step on the Phrase's last Step: in a chain's last entry, nekomata restarts the chain at that step until the row ends, which is our lead-in followed by repeats. A Phrase without a loop ends in `HOPFF`, which silences its track until the row ends, as a PICO-8 SFX that has run out does; nekomata would otherwise repeat it. A Song row's Loop start goes on the first nekomata row of its Chain rows, and its Loop back and Stop on the last.

nekomata takes a row's length from the first pass of its longest chain, where we leave looping Phrases out of a Chain row's length unless every Phrase in it loops. So when a looping Phrase is longer than its Chain row, the Export writes a copy cut to the row's length (`p0a_cut`) for that row; it sounds the same, and is not a Loss.

**The whole Song becomes one Nekomata song.** A game starts a Tune with `song.play(handle, row)` and switches to another on the row's end with `song.jump`, as a PICO-8 game calls `music(n)`. Beside it, `songs/<prefix>_tunes.lua` returns each Tune's name, or `tune<NN>`, with its first row, since `song.compile` refuses keys it doesn't know. nekomata skips an empty row instead of stopping there, so a Tune that ends at an empty Song row gets a Stop on its last row. Each Loose Phrase becomes a Nekomata song of its own, one row long, so a game can play it as a sound effect.

Tempo is kept exactly: the Nekomata song's `bpm` puts the Song's most common Speed at 4 steps per beat, and each other Phrase gets the exact, possibly fractional, `steps_per_beat` its Speed needs. Built-in Instruments become instrument files built on nekomata's Plaits models, and each Custom Instrument a stand-in named after it, built like its nearest Built-in Instrument and listed as a Loss. Instrument files are written only when missing, so an instrument tuned in nekomata's editor survives the next Export. Phrase filters are Losses. All 4 Tracks are written whatever is muted or soloed.

A slide to volume 0 after a sounding Step sounds, as the synth plays it ([#194](https://github.com/adamico/pikutracker/issues/194)): it is written at the previous Step's volume with its `PSL` glide, since nekomata has no fade across one step.

Files are written into a nekomata project folder the user picks, which must hold a `main.lua`. Their names carry the Project's file name as a prefix, and the Export overwrites only its own song names; it owns no Target yet. It has no key of its own, since the Export chords are taken: `NekomataExport` is an action with no default key, bound in `config.ron`, and the Export menu ([#185](https://github.com/adamico/pikutracker/issues/185)) lists it once that exists.

## Considered Options

- **nekomata imports a pikutracker Project.** Rejected for the reasons above.
- **Each Song row as one nekomata row, with Chains kept as chains.** Rejected: the Song row numbers would match, but Phrases would have to be padded with rests and Phrase loops written out in full to keep Chain rows in step, with a padded copy of a Phrase for each place it sits beside different Phrases.
- **One Nekomata song per Tune** (ADR 0039). Rejected now that nekomata has sections: a game could not move from one Tune to another on the beat, and a Loop back to an earlier Tune would need two files.
- **A Nekomata Target that the Project owns, as Picotron Export has.** Deferred: it is bookkeeping over the same files, and can be added without changing them.

## Consequences

- A Song row with 4 Chain rows becomes 4 nekomata rows, and nekomata's chains do not stand for our Chains. Rows are numbered differently in the two editors; the Tune list gives games the rows they need, so a game starts a Tune by name.
- Re-exporting replaces the song files, so edits made to them in nekomata are lost; edits to instrument files are kept.
- nekomata's ADR 0013 still lists "a nekomata export added to pikutracker" as rejected, and is to be amended in the nekomata repository.
