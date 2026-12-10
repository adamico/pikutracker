# Help lists the Anywhere keys after the pane's keys

Help used to list only the focused pane's keys, so no screen named an Anywhere key: Save, Export, Picotron Export, Quit and the rest. A composer who rebound one in `config.ron` had nowhere to check it, and the promise that Help names the Picotron Export key from the active keymap ([#121](https://github.com/adamico/pikutracker/issues/121), [#133](https://github.com/adamico/pikutracker/issues/133)) could not be kept. Help for the Phrase, Chain, Song, Cart view and Log panes now ends with an ANYWHERE section holding every Anywhere key the active keymap binds, in the keymap's order, with Mute and Solo each one line for all four Tracks. Overlays take every key, so Help for an Overlay keeps only that Overlay's keys. Tune name and the Song row marks stay with the Song pane's keys, because they act on the Song cursor's row.

## Considered Options

- Keep Anywhere keys out of Help and drop the promise: cheap, but leaves rebound Anywhere keys undiscoverable.
- A key hint naming Picotron Export where exporting is relevant: covers only the two Exports, and only once the user has already found the key.

## Consequences

- The pane lists grow by about 17 lines. Help's area is 43 rows, so a long list such as the Song pane's continues in a second column, as Help already does for any list too tall for it.
