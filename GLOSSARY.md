# pikutracker

A music tracker for composing PICO-8 music with a Song → Chain → Phrase workflow modelled on the Dirtywave M8, exporting to PICO-8 carts.

## Language

### Our side

**Project**:
The tracker's own saved work: the full Song, its Chains, Phrases and instruments. Richer than what a Cart can hold.
_Avoid_: Song file, module

**Song**:
The top-level arrangement of a Project: rows of Chains, one per Track.
_Avoid_: Arrangement, sequence

**Song row**:
One row of the Song: a Chain, or nothing, for each Track. Its Chains play together, one Chain row at a time.
_Avoid_: Song position, Song line

**Loop start**:
A mark on a Song row: the row that a later Loop back returns to. It becomes PICO-8's flag of the same name on the first Pattern of that row.
_Avoid_: Song loop row, loop point

**Loop back**:
A mark on a Song row that makes playback return, after that row, to the nearest Loop start at or before it, or to Song row 00 if there is none. It becomes PICO-8's flag of the same name on the last Pattern of that row.
_Avoid_: Loop end

**Stop**:
A mark on a Song row: playback stops after that row, even when the row also has a Loop back. It becomes PICO-8's flag of the same name on the last Pattern of that row.

**Tune**:
A run of Song rows that a game starts on its own. A Tune begins at Song row 00 or after a Stop, a Loop back or an empty Song row, and runs until the next of those. Tunes follow from the marks and are never set by hand. When a Loop back returns to a row before the start of its own Tune, the whole Song is one Tune.
_Avoid_: Song (that is the whole arrangement), section, segment, cue

**Tune name**:
An optional name for a Tune, kept on its first Song row.
_Avoid_: Title

**Track**:
One of the Song's 4 vertical lanes, each playing one note at a time. Track 1 plays on PICO-8's first channel, Track 2 on the second, and so on.
_Avoid_: Channel (that is PICO-8's word)

**Chain**:
An ordered list of entries, each either a Phrase (with an optional transpose) or empty. An empty entry leaves its Track silent for that Chain row.
_Avoid_: Block, sequence

**Chain row**:
The k-th entry of every Track's Chain within one Song row. They play together, and the Chain row lasts as long as its longest Phrase without a Phrase loop. If every Phrase in it loops, the longest plays once through and sets the length. Exported as one Pattern.
_Avoid_: Position, bar

**Phrase**:
32 Steps that hold notes; the unit where notes are written. Its length is 1 to 255 Steps, 16 by default, and any Steps past 32 are silent. Steps past the length keep their notes and are shown, but don't play.
_Avoid_: Pattern (that is PICO-8's word), SFX

**Phrase loop**:
The Steps from a chosen Step to the end of a Phrase's length, repeated until the Chain row ends. Steps before it play once as a lead-in.
_Avoid_: Fill, loop start (that marks a Song row), loop point

**Loose Phrase**:
A Phrase that holds something but that no Chain uses. Cart Import keeps a Cart's other SFX as loose Phrases, outside the Claim.
_Avoid_: Orphan Phrase

**Step**:
One row of a Phrase, equivalent to one PICO-8 note: a pitch with its instrument, volume and effect. A Step at volume 0 is silent; it is shown empty, or dimmed as a ghost note where PICO-8 shows one (a slide after a Step with volume, or a Step an arpeggio reads); a note is held by repeating it in the following Steps.
_Avoid_: Row, note (when meaning the whole row)

**Pen**:
The octave, instrument, volume and effect that a newly entered note takes, overwriting all four values of its Step. Typing an instrument, volume or effect into a Step also sets the Pen. It belongs to the user's session, not to the Project.
_Avoid_: Defaults, current instrument

**Instrument**:
What a Step plays: one of the 8 Built-in Instruments or one of the Project's Custom Instruments.
_Avoid_: Waveform (ambiguous), patch

**Built-in Instrument**:
One of PICO-8's 8 fixed sounds (triangle, tilted saw, saw, square, pulse, organ, noise, phaser). They have no settings.
_Avoid_: Waveform

**Exact wavetable**:
A single cycle of a Built-in Instrument's fixed shape (triangle, tilted saw, saw, square, pulse or organ), or a long rendering of PICO-8's noise, written into every music file by Picotron Export so that Picotron plays the same sound PICO-8 does.
_Avoid_: Custom wavetable, exact table

**Custom Instrument**:
An Instrument defined in the Project, either an SFX Instrument or a Waveform Instrument. A Project holds at most 8, numbered 8 to F after the Built-in Instruments' 0 to 7, as a Cart does.
_Avoid_: Sample

**SFX Instrument**:
A Custom Instrument made of a short run of Steps with its own Speed, filters and loop, played relative to C2 by each note that uses it.
_Avoid_: Macro

**Waveform Instrument**:
A Custom Instrument made of one 64-sample looping wave, with its own DETUNE, REVERB and DAMPEN, and a Bass switch that plays it one octave lower.
_Avoid_: Sample, wavetable

**Speed**:
How many Ticks each Step of a Phrase lasts (1–255). Each Phrase has its own Speed; the tempo in BPM is only a readout of it.
_Avoid_: Tempo, BPM (when meaning the stored value)

**Change Speed**:
The command that gives every Phrase in its scope the same typed Speed. Its scope is the selected Song rows or Chain entries, or else the whole Song.

**Scale Speed**:
The command that multiplies the Speed of every Phrase in its scope by the typed Speed over the Speed of the Phrase on show, so Phrases at different Speeds keep their timing against each other. It has the same scope as Change Speed.
_Avoid_: Set Speed

**Tick**:
PICO-8's unit of sound time, about 1/120 of a second.
_Avoid_: Frame

**Clone**:
A new, unused copy of a Chain or Phrase. A cloned Chain still points to the same Phrases.
_Avoid_: Duplicate

**Deep clone**:
A Clone of a Chain that also gets its own copy of each distinct Phrase it uses.
_Avoid_: Full copy

**Playhead**:
The position currently being played. It is separate from the cursor, which is where the user is editing.
_Avoid_: Play cursor

**Play**:
One run of playback, started by Play or an Instrument audition and lasting until it stops or reaches its end. Each play carries its own PlayId, which the Player names in its report when that play has finished (ADR-0032).
_Avoid_: Session, run

**Transport**:
Playing, stopping and previewing what the user hears, together with Mute and Solo. It knows the Playhead and which play is the latest, but not which pane asked to play.
_Avoid_: Player (that is the audio thread's side)

**Selection**:
A rectangle of cells in the focused pane, from the cell where it was started to the cursor. Copy, Cut, nudges, moving rows, Clone and Change Speed act on it instead of the cell under the cursor. Changing pane clears it.
_Avoid_: Block, mark

**Multitrack**:
The view of the Song as it plays: each Track's Steps in time order with their transposes applied, spaced by Ticks so that Steps side by side start together. The cursor moves only from Step to Step.
_Avoid_: Pattern view

**Help**:
The view listing the keys of the focused pane followed by the Anywhere keys, or only the keys of the open list or dialog when one is open, on the half of the screen away from it. It never takes focus, so editing and playback carry on while it is open.
_Avoid_: Cheat sheet, help screen

**Anywhere key**:
A key that works whatever pane has focus, unless an Overlay is open, such as Save, Export menu, Mute or Play Song. Keys that act on the Song cursor's row from any pane, such as Tune name and the Song row marks, belong to the Song pane instead.
_Avoid_: Global key, shortcut

**Overlay**:
A view or question that takes every key while it is open: Speed entry, a question on the status line, the MIDI Import dialog, the File list, the Export menu or the Instrument view. Overlays stack, newest on top, and closing one shows the one it opened over.
_Avoid_: Modal, popup

**Follow**:
A mode in which the Chain and Phrase panes track the Playhead. Moving the cursor by hand turns it off until the next launch; the app remembers Follow as last set with the Follow key. The Song cursor and the Multitrack track the Playhead whenever the Song plays, with or without Follow.
_Avoid_: Auto-scroll

**Preset**:
The set of keys the tracker starts from, PcTracker or M8Style, before the user's own key changes apply.
_Avoid_: Mode, layout

**Mute**:
Silencing a Track without changing timing. A muted Track can still set the length of a Chain row.
_Avoid_: Disable

**Solo**:
Hearing only the marked Tracks, whatever is muted. Several Tracks can be soloed at once, and timing does not change.

### PICO-8 side

**Cart**:
A PICO-8 cartridge file, either `.p8` text or `.p8.png` image.
_Avoid_: Cartridge file, ROM

**SFX**:
One of the Cart's 64 sound slots: up to 32 notes with a speed, loop/length and filter switches. Used for both sound effects and music.
_Avoid_: Sample, sound

**Pattern**:
One of the Cart's 64 music entries: up to 4 SFX played together on PICO-8's channels, plus loop-start, loop-back and stop flags.
_Avoid_: Music (ambiguous), frame

### Picotron side

**Picotron Cart**:
A Picotron cartridge file (`.p64`). It holds its music in separate files beside its code and graphics. A bare "Cart" always means a PICO-8 Cart.
_Avoid_: p64, Picotron cartridge file

### C64 side

**SID**:
The Commodore 64's sound chip, with 3 Voices, each shaped by its own envelope, and one volume for all of them.
_Avoid_: C64 (when meaning the chip)

**Voice**:
One of the SID's 3 sound generators. Track 1 plays on the first Voice, Track 2 on the second and Track 3 on the third; Track 4 has no Voice.
_Avoid_: Channel, Track (those are PICO-8's and ours)

**Subtune**:
One of the songs a single C64 music file holds, started by number. Each Tune becomes one Subtune, in Song order.
_Avoid_: Song, Tune (when meaning the C64 file's)

### nekomata side

**Nekomata song**:
The Lua data for the nekomata game engine that a nekomata game plays, under `songs/`. Like a Song it has rows that play in step and carry Loop start, Loop back and Stop marks, but each of its rows is one Chain row of ours. Nekomata Export writes one for the Song and one per Loose Phrase.
_Avoid_: Song (that is the whole arrangement), song file

**Nekomata step**:
One step of a nekomata phrase. Each Step of ours becomes one nekomata step, written at the steps per beat its Speed needs, so it lasts as long as the Step. In a split Phrase, each Step becomes several nekomata steps that share its length. nekomata counts 6 of its own ticks in every nekomata step, whatever the tempo, where a Step lasts Speed Ticks.
_Avoid_: Step (that is ours), row

**Sliced sample**:
A sample that Nekomata Export writes for an SFX Instrument, or for noise with NOIZ, cut into 88 slices of equal length, one per semitone from nekomata's C0, so pitch 0 is slice 24. The note picks the slice, which plays once at its own speed. The slices from the lowest to the highest pitch played are filled and the others are silent.
_Avoid_: Multisample, drum kit

**Split Phrase**:
A Phrase that Nekomata Export writes with several nekomata steps per Step, the same number for every Step, because it holds a fade, a slide to another volume, a drop on a Built-in Instrument, or an arpeggio that one `ARP` can't play exactly, such as any on an SFX Instrument. It lasts as long as before, but its step numbers differ from the tracker's.
_Avoid_: Subdivided Phrase, fine Phrase

**Filtered Instrument**:
An Instrument together with the filters of the Phrase playing it, counting only those that change its sound. Nekomata Export writes one instrument file for each, named after both, such as `song_saw_buzz`. An SFX Instrument's name also has `_sfx`, and a Custom Instrument's own DAMPEN counts like the Phrase's. REVERB is never part of it.
_Avoid_: Variant, patch

**Tune list**:
The file written with a Nekomata song that gives each Tune's name and its first row, for a game to start it by.
_Avoid_: Index, manifest, Tune map

### Between them

**Export**:
Compiling a Project into something another program plays: a Cart (PICO-8 Export), a Picotron Cart (Picotron Export), a C64 music file (C64 Export), audio files (Audio Export) or Nekomata songs (Nekomata Export). May lose information the destination cannot hold.
_Avoid_: Save (saving writes the Project)

**Export menu**:
The Overlay that lists every Export, and Nekomata Export To, for the user to pick one to run.
_Avoid_: Export dialog, export list

**PICO-8 Export**:
The Export into the Project's Target Cart, writing only inside the Claim.
_Avoid_: Cart Export (a Picotron Cart is a cart too)

**Picotron Export**:
The Export into the Project's Picotron Target: each Tune into its own music file, and each Loose Phrase into `sfx/0.sfx` as the track numbered as the Phrase. It keeps the Project's structure where Picotron has an equivalent and lists what it lost, without promising the same sound.
_Avoid_: Conversion, port

**C64 Export**:
The Export into the Project's C64 Target, one Subtune per Tune. Like Picotron Export, it keeps the Project's structure where the SID has an equivalent and lists what it lost, without promising the same sound. Track 4 is never heard.
_Avoid_: SID Export, conversion

**C64 Target**:
The one GoatTracker song file (`.sng`) a Project Exports into, if any. The Project owns the whole file. A C64 player file (`.sid`) is made from it in GoatTracker.
_Avoid_: SID file (it is not one)

**Nekomata Export**:
The Export of the Song into one Nekomata song, in which a game starts each Tune at its own row, and of each Loose Phrase into a Nekomata song of its own. It writes into a nekomata project folder picked at its first Export and remembered for the Project in `state.ron` (Nekomata Export To picks another), and refuses a folder that is not a nekomata project. It keeps the Project's structure where nekomata has an equivalent. Unlike Picotron Export, it promises that each Tune sounds as it does in the tracker, except for the Losses it lists. The engine is not changed to fit it.
_Avoid_: nekomata import, conversion

**Audio Export**:
The Export of each Tune and each Loose Phrase into its own audio file, sounding as the tracker plays it, with all 4 Tracks whatever is muted or soloed. It needs no Target Cart and no Claim, and refuses only pitches PICO-8 could not play.
_Avoid_: Render, bounce, Ogg Export

**Loss**:
Something a Picotron Export, a C64 Export or a Nekomata Export could not carry over: a Custom Instrument it cannot rebuild, written as a triangle placeholder named after it; the parts of an SFX Instrument its rebuild leaves out, such as vibrato or NOIZ; or a Phrase's filters, dropped. A Nekomata Export carries over Custom Instruments and every filter but REVERB. Its Losses are: the REVERB of a Custom Instrument, or of a Phrase where it is heard; a note on a sliced sample transposed past its slices; a slide to another pitch on an SFX Instrument; a slide to another volume that starts the repeats of a Loose Phrase; a note that starts inside a slice too long to place it in time; a Tune listed under a suffixed name because its Tune name is taken; an arpeggio above Speed 28 whose Phrase loop is out of `HOP`'s reach, or above Speed 168 beside a slide; and a looping Loose Phrase that replays its lead-in on every repeat. Each is one warning in the Log that jumps to where it is; it does not stop the Export. Unlike a refusal, which writes nothing.
_Avoid_: Error, failure (those stop an Export)

**Target Cart**:
The one Cart a Project Exports into, if any. A Project can have no Target Cart, for example after a MIDI Import.
_Avoid_: Linked cart, output cart

**Picotron Target**:
The one Picotron Cart a Project Exports into, if any, and the music files in it that the Project owns: one per Tune, and `sfx/0.sfx` for the Loose Phrases. The Project owns those files and nothing else in the Picotron Cart. A Project can have a Picotron Target, a Target Cart, both or neither.
_Avoid_: Picotron cart (when meaning the files the Project owns)

**Leftover file**:
A Tune's music file the Project owns in its Picotron Target that no longer matches any Tune, for example after two Tunes merge. Picotron Export deletes it, asking first if it was changed in Picotron.
_Avoid_: Orphan, stale file

**New Cart**:
A `.p8` Cart the tracker made itself to be a Project's Target Cart, rather than one the user picked. Once made, it is an ordinary Target Cart.
_Avoid_: Blank cart, empty cart

**Claim**:
The SFX slots and the range of Patterns in the Project's Target Cart that the Project owns. The SFX part is any set of slots; the Pattern part is one contiguous range. Export writes only inside the Claim.
_Avoid_: Reservation, allocation

**Claimed-bytes hash**:
A fingerprint of the Target Cart's bytes inside the Claim, taken at Cart Import, when a New Cart is made, and after each Export. When the Cart no longer matches it, those bytes were changed outside the tracker.
_Avoid_: Checksum

**Import**:
Reconstructing a Project from outside material: a Cart's SFX and Patterns (Cart Import) or a Standard MIDI File (MIDI Import).
_Avoid_: Load (loading reads a Project)
