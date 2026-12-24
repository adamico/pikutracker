# A window taller than wide gets a portrait layout

When the window is taller than it is wide, the Phrase, Chain and Song panes keep their places at the top and the right-hand slot, which holds the Multitrack, the Log, the Cart view, the File list and the Export menu, moves below them at the full width. The landscape frame in such a window left most of it black: a tall 1080×1920 screen showed it at ×1.

The landscape frame stays 640×360. The portrait frame has no fixed size: the shell takes the largest whole scale at which the smallest portrait frame fits, then gives the frame every whole cell the window has at that scale. A fixed 360×640 frame would draw at ×1 in half of a 1920×1080 screen, which is a common tile and barely taller than wide.

## Consequences

- There are two smallest portrait frames, 60×70 cells and 78×62. A wider frame lets Help use a third column, so it needs fewer rows. Either one fits every Help list of both Presets.
- The upper panes have a fixed height, enough for a Phrase's 32 Steps. Extra rows go to the slot below, and extra columns to the Chain and Song panes and the slot.
- The layout is an argument to the App's drawing and not part of its state, so resizing changes no cursor, focus, Selection or open view. Tab visits the panes in the same order in both.
- A view that draws in the slot must draw from the slot's own row, not from the top of the screen.
- The Cart view lists its checks beside the slot maps when there is no room below them. MIDI Import puts its second column in the slot, and a status line too long for the width takes more rows. In landscape a long status line is still cut off.
- On a portrait monitor the window opens in the portrait layout.
