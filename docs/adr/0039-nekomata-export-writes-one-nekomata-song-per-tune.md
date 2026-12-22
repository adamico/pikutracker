# Nekomata Export writes one Nekomata song per Tune, with Tracks kept in step
_Superseded by [ADR 0040](0040-nekomata-export-writes-each-chain-row-as-a-nekomata-row.md): nekomata's rows now play in step and carry loop marks (nekomata ADR 0036), so each Chain row becomes one nekomata row, with no padding or unrolling, and the whole Song becomes one Nekomata song._

Nekomata Export compiles the Project into Lua song files for the nekomata game engine (`songs/<name>.lua`, read by nekomata's `song.compile`), as a fifth kind of Export beside Cart, Picotron, C64 and Audio Export. Each Tune becomes one Nekomata song, and each Loose Phrase one Nekomata song of a single row that does not loop, so a game can play it as a sound effect. Like Picotron Export ([ADR 0034](0034-picotron-export-writes-one-file-per-tune.md)) and C64 Export ([ADR 0036](0036-c64-export-writes-a-goattracker-song.md)), it keeps the Project's structure (Song rows, Chains with their transposes, Phrases) wherever nekomata has an equivalent, lists what it could not carry over as Losses, and makes no promise about sound. nekomata is not changed to fit it.

We chose an export here over an import in nekomata because pikutracker already has the machinery an Export needs (Tunes, Losses, the Log), it is the only side that fully understands its own Project, and nekomata's song format is plain Lua data that its song editor opens. An import would tie the engine to pikutracker's Project format and pull PICO-8's model into it, which nekomata's ADR 0013 refuses. That ADR lists "a nekomata export added to pikutracker" as rejected; it predates nekomata's ADR 0028, which gave nekomata the same Song → Chain → Phrase arrangement, and is to be amended in the nekomata repository.

nekomata's tracks run free: each moves to its next Chain entry when its own Phrase ends, where pikutracker holds every Track until the Chain row's longest Phrase ends ([ADR 0005](0005-chain-rows-play-in-lockstep.md)). So the Export keeps Tracks in step itself: it pads each Phrase with rests to its Chain row's length and writes each Phrase loop out in full until the row ends. An exported Phrase that comes out longer than nekomata's editor allows (64 steps) is split across Chain entries. Tempo is kept exactly: the Nekomata song's `bpm` puts the Tune's most common Speed at 4 steps per beat, and each other Phrase gets the exact, possibly fractional, `steps_per_beat` its Speed needs.

Files are written into a nekomata project folder the user picks, which must hold a `main.lua`. Their names carry the Project's file name as a prefix, and the Export overwrites only its own names; it owns no Target yet, so files that no longer match a Tune are left behind. Phrases and Chains are named after their numbers in the tracker (`p0a`, `c1f`), so the numbers match in both editors. Built-in Instruments become instrument files built on nekomata's Plaits models, not on samples rendered by the tracker, so they stay editable in nekomata's instrument editor.

## Considered Options

- **nekomata imports a pikutracker Project.** Rejected for the reasons above.
- **Free-running tracks, as nekomata writes them.** Rejected: a Tune whose Phrases differ in length would drift apart, and would not play as the composer heard it.
- **A `HOP` back to the Phrase loop's first Step, instead of writing the loop out.** Rejected: in a song a `HOP` keeps its track in that Phrase for good, so the loop could not end with its Chain row.
- **A Nekomata Target that the Project owns, as Picotron Export has.** Deferred: it is bookkeeping over the same files, and can be added without changing them.

## Consequences

- A Tune whose Loop back returns to a Loop start after its first row has no direct equivalent, since nekomata loops only whole songs and a `HOP` jumps only within a Phrase. How it is exported is decided separately.
- The padding and the written-out loops are what nekomata's editor shows. Re-exporting replaces them; editing the Nekomata song in nekomata and then exporting again overwrites those edits.
