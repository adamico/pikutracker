# pikutracker manual

pikutracker is a desktop tracker for making PICO-8 music with the keyboard. This manual explains how a Song is built, how each Export works, the default shortcuts and the settings. For a short introduction, see the [README](README.md).

## Install

Download the archive for your system from [GitHub Releases](https://github.com/adamico/pikutracker/releases).

### Linux

The build is for x86_64 and needs ALSA (`libasound`).

```sh
tar -xzf pikutracker-X.Y.Z-x86_64-linux.tar.gz
./pikutracker-X.Y.Z-x86_64-linux/pikutracker
```

### Windows

Unzip `pikutracker-X.Y.Z-x86_64-windows.zip` and run `pikutracker.exe`. The app isn't signed, so Windows may show a warning the first time. Click "More info", then "Run anyway".

### macOS

The build works on Apple Silicon and Intel Macs. The app isn't signed, so you have to remove the quarantine flag before you run it:

```sh
tar -xzf pikutracker-X.Y.Z-macos.tar.gz
cd pikutracker-X.Y.Z-macos
xattr -d com.apple.quarantine pikutracker
./pikutracker
```

The shortcuts use Ctrl, not Cmd. Option works as Alt, and you may need to hold fn for the F keys.

### From source

Run `cargo run --release -p pikutracker`. You also need a C compiler for the Ogg Vorbis encoder.

## How a Song is built

![The pikutracker screen. On the left, the Phrase pane shows the 8 Steps of Phrase 01, from A-2 down to D-2 and back up to G-2, under its settings and the NOTE, INST, VOL and FX column headers. In the middle, the Chain pane shows Chain 00, which lists Phrases 00, 00 and 01; below it, the Song pane: in row 00, Track 1 plays Chain 00 and Track 2 plays Chain 02; in row 01 they play Chains 01 and 03. On the right, the Multitrack shows the Song as it plays: Track 1's and Track 2's Steps in time order, with Song rows 00 and 01 numbered in its gutter.](https://raw.githubusercontent.com/adamico/pikutracker/main/docs/images/song-chain-phrase.png)

The Phrase pane is on the left, the Chain and Song panes are in the middle, and the Multitrack is on the right. The file list, the Log and the Cart view open over the Multitrack.

When the window is taller than wide, the Multitrack moves below the other panes and gets the extra height. The keys stay the same, and you keep your cursor and open views when you resize the window.

The panes are:

- **Multitrack**: the Song as it plays. Its columns, TRACK 1 to TRACK 4, show each Track's Steps in time order with their transposes applied, spaced by Ticks so that Steps side by side start together. A Step that lasts longer than its neighbours has a tail (`|`). Phrase loops repeat until their Chain row ends. Song row numbers and marks run down its gutter, and its title shows the Song row in view. It follows the Playhead while the Song plays, and it scrolls when you move the Song cursor to another row. When you focus it, the cursor moves from Step to Step. Up and Down go to the previous or next Step of a Track, and Left and Right go to the Step playing at that time on the next Track. The Song, Chain and Phrase panes show where the cursor is, and Tab takes you to that Step in the Phrase pane to edit it.
- **Song**: the whole piece, from top to bottom. Each Song row has one Chain per Track, or none. A Song has up to 256 rows.
  - **Loop start, Loop back and Stop**: marks on a Song row, shown beside its number, which become PICO-8's flags of the same name. After a Loop back row (`<`), playback returns to the nearest Loop start (`>`) at or before it, or to row 00 if there is none. Playback ends after a Stop row (`|`), at an empty row, or after the last row. You can put more than one mark on a row: Loop start and Loop back show `=`, Loop start and Stop `/`, Loop back and Stop `[`, and all three `#`. When a row has both Loop back and Stop, Stop wins.
  - **Track**: one of the Song's 4 columns (T1 to T4), played by one voice. Track n Exports to PICO-8's channel n − 1.
- **Chain**: a list of up to 16 Phrases, played in order. The same Phrase can appear more than once, and each entry can transpose it.
  - **Chain row**: entry K of every Track's Chain in the same Song row. They start together and become one PICO-8 Pattern.
- **Phrase**: 1 to 32 Steps (16 by default) with its own speed. This is where you write notes. A Phrase usually becomes one PICO-8 SFX. If a Chain transposes it, the transposed copy is exported as another SFX.
  - **Phrase loop**: set with the LOOP start and end beside the speed, which work like those of a PICO-8 SFX. With end 00, the start is the length and nothing loops. With start below end, Steps start to end − 1 repeat until the Chain row ends, after the Steps before them play once. Any other pair plays all 32 Steps. A `<` beside the row label marks where the loop starts.
  - **Step**: one row of a Phrase: a note, its instrument, volume and effect. It is the same as one note of a PICO-8 SFX.

In the screenshot, Song row 00 plays Chain 00 on Track 1 and Chain 02 on Track 2. Chain 00 plays Phrase 00 twice, then Phrase 01. The cursor is on that Phrase 01, so the Phrase pane shows its 8 Steps.

### Writing bottom-up

You can also write the Phrases first and arrange them later. Move the cursor to the number in the title of the Chain or Phrase pane and type another one. The pane shows that Chain or Phrase, even if you don't use it anywhere yet. When you move the cursor in the Song or Chain pane, you go back to what's under the cursor.

### Coming from the M8

The workflow and the optional M8-style keys come from the Dirtywave M8. You can read more about them in its [operation manual](https://dirtywave.com/pages/resources-downloads). Some things are different:

- The Song, Chain and Phrase panes are all on one screen.
- Each Chain row starts on every Track at once, because PICO-8 plays its 4 channels that way.
- There's no note-off or hold marker. To hold a note, repeat it on the next Steps, as in PICO-8.

## Saving and the status line

Ctrl+S saves the Project as a `.ptrk` file. The status line at the bottom shows the Project's name, with a `*` if you have unsaved changes. When pikutracker asks you something, the status line shows the keys you can use, including the ones you changed in `config.ron`.

## Export

Ctrl+E opens the Export menu, with all the Exports and the file or folder they write to. Pick one with the arrows and press Enter. The menu remembers your last choice, so you can repeat an Export with Ctrl+E then Enter. You can also give each Export its own key in `config.ron`.

### PICO-8 Export

PICO-8 Export writes into a Cart. The first one opens the Cart view: press Enter on its Cart field, then pick a Cart or type a name to create a New Cart, an empty `.p8` file next to the Project.

### Picotron Export

Picotron Export writes into a Picotron Cart. The first one opens the File list to pick a `.p64` Picotron Cart or type a name to create one, and the music goes into its `sfx/` folder, one file per Tune. Alt+N names the Tune under the Song cursor; its file is then `N_name.sfx` instead of `N.sfx`, and the Song pane shows the name beside the Tune's first row and in its title.

#### Playing exported music in Picotron

Picotron Export writes PICO-8's triangle, tilted saw, saw, square, pulse and organ into every music file as wavetables of their own, and the Built-in Instruments read them. Picotron finds a wavetable by an absolute address, so these instruments only sound right while the music file sits at `0x30000`. That is where Picotron's tracker loads it, and where a cart's `sfx/0.sfx` is loaded on run. If you load a music file somewhere else, they read whatever is at `0x38000`–`0x40000`.

If you load a music file at another address, point its instruments at their tables again:

```lua
-- base: where the music file was loaded, e.g. 0x80000
local function rebase_wavetables(base)
  for i = 0, 127 do
    local d = base + 0x10000 + i * 0x200 + 0x1e8
    local address = peek(d) << 8 | peek(d + 1) << 16
    if address >= 0x38000 and address < 0x40000 then
      address += base - 0x30000
      poke(d, address >> 8 & 0xff, address >> 16 & 0xff)
    end
  end
end
```

### C64 Export

C64 Export writes a song for the Commodore 64. The first one opens the File list to pick a GoatTracker song (`.sng`) or type a name to create one. Tracks 1 to 3 play on the Commodore 64's 3 Voices, and Track 4 is not heard. Open the song in [GTUltra](https://github.com/jpage8580/GTUltra) or GoatTracker 2 to edit it further or to pack it into a `.sid`.

#### Packing a C64 Export into a `.sid`

The song plays on NTSC at 2× speed, so that the C64's player runs about as often as PICO-8's Tick. GoatTracker's notes are tuned for PAL, though, and on NTSC every note sounds about 65 cents sharp. GTUltra's `gt2reloc` reads NTSC and 2× from the song; give it a base pitch of 423.9 Hz to bring the notes back in tune:

```sh
gt2reloc song.sng song.sid -G423.9
```

In GTUltra, set the same base pitch before packing.

### Audio Export

Audio Export writes each Tune of the Song to its own Ogg Vorbis file, `<project>_N_name.ogg`, or `<project>_N.ogg` for a Tune without a name. It also writes each Phrase that no Chain uses as a sound effect, `<project>_sfx_NN.ogg`, NN being the Phrase number. Each sounds as the tracker plays it, with all 4 Tracks whatever is muted or soloed. Each file ends at the last Tick of its Tune or Phrase. When that loops, `LOOPSTART` and `LOOPLENGTH` comments mark the looped part in samples, so a game engine can loop it. It asks for the folder each time, starting from the Project's, and overwrites files already there. It needs no Cart, and a Song too big for one still exports, but a note PICO-8 could not play stops it, as it stops PICO-8 Export.

### Nekomata Export

Nekomata Export writes songs for the nekomata game engine into a nekomata project folder, which the first one asks for. Nekomata Export To picks another folder.

The songs need nekomata 4.0 or later.

It writes the Song as one nekomata song, with a list of the row each Tune starts at, and each Phrase that no Chain uses as a song of its own. Notes, volumes, Speeds, transposes, loops and Stops carry over, and so do slides, vibrato, drops, fades and arpeggios.

Each Step becomes one nekomata step. A Phrase with a fade, a slide to another volume, or a drop on a Built-in Instrument gets up to 8 nekomata steps per Step, so that the volume or pitch can change across the Step. A Phrase with an arpeggio that nekomata can't play exactly as one command also gets several, and so does one with an arpeggio on an SFX Instrument or on noise without NOIZ. It lasts as long as before, but its step numbers differ from the tracker's. When the repeats of a Phrase loop start differently from its first pass, the steps that only the repeats play come after the Phrase's last Step. This happens when a note plays on into the loop and the loop ends on something else, or when that note is on an SFX Instrument or on noise with NOIZ.

Each Built-in Instrument plays a sample of PICO-8's own wave, at the level it has in the tracker. Noise without NOIZ gets brighter and louder with pitch, as it does in the tracker, so its Steps have lower volumes at low pitches. A Phrase that plays this noise is written once for each transpose it is played at, because its volumes differ. A Waveform Instrument plays a sample of the wave you drew, with its Bass, DETUNE and DAMPEN. The samples go in the game's `sfx/` folder, and every Export rewrites them. The instrument files go in `instruments/` and are written only when missing, so your changes to them are kept. Delete an instrument file to get the exported one back. A Custom Instrument's file is named after its number and name, with `_sfx` for an SFX Instrument and its DAMPEN, such as `song_inst9_bass_sfx_dampen2.lua`. When you change its name, its kind or its DAMPEN, the next Export writes a new file and leaves the old one. Your other changes to it reach the game through its sample.

An SFX Instrument plays its own notes, Speed, effects, loop and filters, at the same speed on every pitch. Its sample holds one recording for each pitch, from the lowest to the highest your Project plays on it, each as long as the longest note needs. In nekomata, a note outside that range is silent. So is a longer note once its recording ends. Long notes on a looping SFX Instrument make a big sample: about 4 MB for each second of the longest note.

Noise with NOIZ also has one recording for each pitch, as long as the longest note needs, so the same limits apply. Its level is the same at every pitch. Vibrato, drops and arpeggios don't change it in the tracker, so they are left out. A slide to another pitch jumps there at once in the tracker, so it becomes a new note.

NOIZ, BUZZ, DETUNE and DAMPEN carry over. An Instrument gets one instrument file for each combination of these filters that Phrases play it with, such as `song_saw.lua` and `song_saw_buzz.lua`. A filter that doesn't change the Instrument's sound adds no file.

These are lost or changed:

- REVERB is dropped from a Custom Instrument, and from a Phrase where the tracker plays it. You can add reverb or delay in nekomata.
- A note on an SFX Instrument, or on noise with NOIZ, is silent when its transpose takes it above D#7 or below C0 in nekomata.
- A slide to another pitch on an SFX Instrument becomes a new note, which starts the Instrument again.
- When a looping Phrase that no Chain uses starts on a slide, its repeats don't slide from the volume of the last Step.
- An arpeggio, or a note that goes on after a vibrato or a drop, can play an SFX Instrument out of time. This happens only when the Project also holds a note of more than about 4 seconds on that Instrument.
- At Speeds above 28, an arpeggio is dropped when its Phrase loop starts or ends too late for nekomata to jump to. At Speeds above 168, it is also dropped when its Phrase holds a slide on a Built-in or Waveform Instrument.
- A looping Phrase that no Chain uses plays its lead-in again on every repeat.
- A Tune whose name is already taken is listed under a name with a number added.

The Log lists what each Export lost.

Some slides start from another pitch than in the tracker, and the Log doesn't list them. After a rest, nekomata slides from the last note heard, and the tracker from the pitch of the silent Step. On a Phrase's first Step, nekomata slides from the note before the Phrase, and the tracker from C4. The slide still ends on its own pitch.

## Default shortcuts

These are the keys of the default PcTracker preset. The M8-style column applies only when you switch presets under [Settings](#settings). "X+R" means hold X, then press R. Keys marked "same" are the same in both presets.

### Project

| Action | PcTracker | M8-style |
| --- | --- | --- |
| New Project | Ctrl+N | same |
| Open Project | Ctrl+O | same |
| Save | Ctrl+S | same |
| Save as | Ctrl+Shift+S | same |
| Import a Cart or MIDI file | Ctrl+I | same |
| Export menu | Ctrl+E | same |
| Quit | Ctrl+Q | same |

### Moving around

| Action | PcTracker | M8-style |
| --- | --- | --- |
| Move the cursor | Arrows | same |
| Next / previous pane (Phrase, Chain, Song, Multitrack) | Tab / Shift+Tab | same, or Shift+Arrows |
| Jump 16 Song rows, or to the next filled Chain or Phrase | Alt+Arrows | X+Arrows |
| Open the instrument under the cursor (Phrase pane) | Enter | same |
| Cancel | Esc | same |

### Editing

| Action | PcTracker | M8-style |
| --- | --- | --- |
| Enter a note (Phrase pane, note column) | Z–M lower octave, Q–U upper octave | Q–P |
| Octave down / up | [ / ] | same |
| Type a value | 0–9, A–F | same |
| Change the value by 1 | Ctrl+Up / Ctrl+Down | Z+Right / Z+Left |
| Change the value by a larger step (an octave for notes) | Ctrl+Shift+Up / Ctrl+Shift+Down | Z+Up / Z+Down |
| Clear | Delete | same |
| Insert row | Insert | same |
| Delete row | Ctrl+Delete | same |
| Move the selected rows up / down | Alt+Up / Alt+Down (while selecting) | X+Up / X+Down (while selecting) |
| Undo / redo | Ctrl+Z / Ctrl+Y | same |
| Select | Shift+Arrows | X+Shift, then Arrows |
| Select by a jump | Shift+Alt+Arrows | X+Left / X+Right (while selecting) |
| Drop the selection | Esc, or an arrow without Shift | Esc |
| Copy | Ctrl+C | X (while selecting) |
| Cut | Ctrl+X | Z+X |
| Paste | Ctrl+V | Z+Shift |
| New unused Chain or Phrase under the cursor | Ctrl+Shift+N | Double-tap Z |
| Clone the Chain or Phrase under the cursor | Ctrl+D | Z (while selecting) |
| Clone Chains together with their Phrases | Ctrl+Shift+D | same |
| Set or clear Loop start on the Song row | Ctrl+R | X+R |
| Set or clear Loop back on the Song row | Ctrl+Shift+R | X+B |
| Set or clear Stop on the Song row | Ctrl+P | X+P |
| Name the Tune holding the Song row, or clear its name | Alt+N | X+N |
| Set one Speed on every Phrase in the selection, or else the Song | Ctrl+Shift+T | same |
| Scale Speeds by a ratio, keeping Phrases in time | Alt+T | Z+T |
| Purge unused Chains and Phrases | Ctrl+Shift+P | same |

### Playback

| Action | PcTracker | M8-style |
| --- | --- | --- |
| Play / stop the focused pane | Space | same |
| Play the Song from the cursor | Shift+Space | same |
| Mute Track 1–4 | F1–F4 | same |
| Solo Track 1–4 | Shift+F1–F4 | same |
| Clear mutes and solos | F9 | same |
| Toggle Follow | F10 | same |

### Views

| Action | PcTracker | M8-style |
| --- | --- | --- |
| Show / hide the Cart | Ctrl+T | X+T |
| Show / hide the log | Ctrl+L | X+L |
| Show / hide Help | Ctrl+H | X+H |

## Settings

You don't need a settings file. To use the M8-style key preset or rebind keys, copy `config.example.ron` to the path for your system, name it `config.ron` and edit it. The file explains each option.

| System | Settings file |
| --- | --- |
| Linux | `~/.config/pikutracker/config.ron` (or `$XDG_CONFIG_HOME`) |
| Windows | `%APPDATA%\pikutracker\config\config.ron` |
| macOS | `~/Library/Application Support/pikutracker/config.ron` |

pikutracker keeps Follow, the Pen (octave, instrument, volume and effect for new notes), MIDI table edits and your recent Projects in `state.ron`. It's in `~/.local/state/pikutracker` (or `$XDG_STATE_HOME`) on Linux, in `%LOCALAPPDATA%\pikutracker\data` on Windows, and next to `config.ron` on macOS.
