# Picotron Export writes Loose Phrases into `sfx/0.sfx`, track for Phrase number

A Project can be a pack of a game's sound effects: Loose Phrases and no Song. Picotron Export, which wrote only Tunes ([ADR 0034](0034-picotron-export-writes-one-file-per-tune.md)), refused it as an empty Song. It now also writes every Loose Phrase into one music file, `sfx/0.sfx`, as the track numbered as the Phrase, with no patterns: Phrase `1A` is track `0x1A`, which a game plays with `sfx(0x1a)`. Each Loose Phrase is translated directly, as one PICO-8 SFX: PICO-8 Export's compiler makes it one SFX, as Audio Export plays it on its own ([ADR 0037](0037-audio-export-writes-each-tune-and-loose-phrase-as-ogg-vorbis.md)), and ADR 0034's field-by-field translation makes that SFX one track. We chose `sfx/0.sfx` because it is where a Picotron cart keeps the sound effects `sfx(n)` plays, it is the only place the exported wavetables play as written (ADR 0034 reads them at `0x30000`), and Tune files count from 1 so it was free.

## Considered Options

- **A music file with its own name, such as `sfx/sfx.sfx`.** Rejected: the game would have to load it and rebase its wavetables before `sfx(n)` could play it.
- **One music file per Loose Phrase.** Rejected: Picotron plays a cart's sound effects as tracks of one file.
- **Tracks packed in Phrase order.** Rejected: adding or removing a Phrase would renumber every `sfx(n)` after it, and the number the tracker shows would not be the one the game calls.
- **Phrases in Chains that no Song row plays count as loose.** Rejected: a Loose Phrase stays one that no Chain uses, as in Audio Export. A Phrase in a Chain is meant as music.
- **Write Loose Phrases into the Claim on PICO-8 Export too.** Left out: it changes what a Claim is, and is its own decision.

## Consequences

- A Project with Tunes and Loose Phrases exports both. With neither, Picotron Export refuses with `NOTHING TO EXPORT`.
- Each track has its Phrase's Speed, its Steps up to its length, and its Phrase loop as the track's loop, as ADR 0034 gives an SFX. Track numbers of Phrases in Chains, and of empty Phrases, are left as empty tracks. A Project has at most 256 Phrases and a music file holds 399 tracks, so every Phrase has its own track.
- `sfx/0.sfx` carries its own instruments as every music file does, and has the same Losses and pitch refusals. A filter Loss jumps to the Phrase's first Step. A Custom Instrument used by a Tune and a Loose Phrase is listed once. A Loose Phrase has no transpose and its Steps hold only pitches PICO-8 plays, so in practice it never refuses.
- A Loose Phrase's track has no pattern to end it, so a looping one wraps forever: a rebuilt SFX Instrument note carried across its wrap always loses RESTART, where a Tune's loses it only if the Chain row plays past the wrap.
- `sfx/0.sfx` is an owned file of the Picotron Target, so a later Export overwrites it, asking first if it was changed in Picotron. An unowned `sfx/0.sfx` refuses the Export, as an unowned Tune file does; the Log item goes to the first Loose Phrase, since no Tune name can move it.
- `sfx/0.sfx` is never a Leftover file. With no Loose Phrases left, the Export leaves it in the Picotron Cart as it is, still owned. The expected use is one Export, after which the sounds are refined in Picotron.
