<p align="center">
  <img src="data/icons/hicolor/scalable/apps/net.dunevent.Vexed.svg" width="128" alt="Vexed icon">
</p>

# Vexed

The classic Palm OS block-matching puzzle, rebuilt for GNOME and Phosh with Rust and libadwaita

Slide blocks left and right, let gravity take them, and bring matching blocks together until the board is clear. Do it in par or fewer moves, and the score stays low. Every rule, every pack, and every level from Vexed 2.2 is here, laid out for a phone held in one hand and just as at home in a desktop window.

## Screenshots

<p align="center">
  <img src="docs/screenshots/intro.webp" height="600" alt="The intro animation spelling out VEXED">
  <img src="docs/screenshots/game.png" height="600" alt="A level in progress in phone mode">
  <img src="docs/screenshots/solution.png" height="600" alt="Stepping through a solution in dark mode">
  <img src="docs/screenshots/packs.png" height="600" alt="The level pack list with progress and scores">
  <img src="docs/screenshots/levels.png" height="600" alt="A pack's level list with par badges">
  <img src="docs/screenshots/classic.png" height="600" alt="The original Palm block set">
</p>

<p align="center">
  <img src="docs/screenshots/wide.png" width="800" alt="A level in a wide desktop window">
</p>

## Features

### The whole game

- All 48 level packs from Vexed 2.2, 2,878 levels in all, from the Children's Pack to Impossible, Confusion, Panic, Twister, and Variety 1–41
- Par scoring that matches the original, including the penalty for peeking at a solution
- Your best move count on every level is kept, shown as a badge against par
- The original intro, rebuilt from its board, plus eight level-load transitions

### When you're stuck

- Unlimited undo and redo
- Memorize a position and recall it later to try another line
- Restart a level without losing your moves: they stay on the redo stack
- Block Check: press and hold a block, or a block type in the live tally below the board, to show only that type
- Replay your best solve of any level
- Step through the stored solution, move by move, forward or back

### Level packs

- Browse packs and levels with solved counts, scores, and per-level results
- Import packs in `.ini` or Palm `.pdb` format
- Export any pack as `.ini`
- Clear the solved levels in a pack to play it fresh

### Look and feel

- Eight block sets: a new scalable Vexed set, an optional SuperTuxKart character set, and the six original Palm hi-res sets
- Animated slides, falls, erases, and level transitions, each of which can be turned off for faster play
- Follows the system light and dark style

### Phone and desktop

- Built for phone screens first, with every control in reach of a thumb
- Scales up to desktop windows without stretching the board out of shape
- Touch, mouse, and keyboard controls, with shortcuts for every action (press F1 for the list)

## Installing

### Flatpak (recommended)

| <a href="https://ajdunevent.github.io/AJHub/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://ajdunevent.github.io/AJHub/badges/button-dark.svg"><img src="https://ajdunevent.github.io/AJHub/badges/button-light.svg" alt="AJHub, published with FrogPak" height="48"></picture></a> | <a href="https://furihub.github.io/repo/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://furihub.github.io/repo/badges/button-dark.svg"><img src="https://furihub.github.io/repo/badges/button-light.svg" alt="FuriHub, published with FrogPak" height="48"></picture></a> |
| --- | --- |
| x86_64 & aarch64 | aarch64 only |

### Building from source

Flatpak builds use `build-aux/dev.sh`, which asks for the architecture, the output, and the build profile.

To run straight from the source tree, you need GTK 4.14 and libadwaita 1.5 or newer:

```sh
cargo run
cargo test
```

`cargo test` checks that every bundled level's stored solution solves it.

## AI Disclaimer

This project has relied extensively on AI-assisted development, primarily Anthropic's Claude (various models), under human direction and manual testing.

### Contribution Profile

```
Phase                    Human █                  ░ AI
───────────────────────────────────────────────────────
Requirements & Scope      100% ████████████████████  0%
Architecture & Design      50% ██████████░░░░░░░░░░ 50%
Implementation              5% █░░░░░░░░░░░░░░░░░░░ 95%
Testing                    85% █████████████████░░░ 15%
Documentation              20% ████░░░░░░░░░░░░░░░░ 80%
```

## Credits

Vexed was written by James McCombe and released under the GPL in 1999. Later versions came from the Vexed SourceForge Project: Mark Ingebretson, Wolfgang Gaertner, Scott Ludwig, Daniel Holth, and Marcin Orlowski. The original graphics are by Matt McClintock, David Croy, and Lukasz Grupa. The level packs are by James McCombe, Steve Haynal, and the Vexed Development Team.

The SuperTuxKart block set uses character icons from SuperTuxKart. See [`data/blocksets/supertuxkart/CREDITS.md`](data/blocksets/supertuxkart/CREDITS.md) for authors and licences.

## License

The code is GPL-3.0-or-later. See [LICENSE](LICENSE). The level packs and original art come from Vexed 2.2, which is GPL-2.0-or-later, and are used here under GPL-3.0-or-later.

The SuperTuxKart block set is a separate work under its own licences: six icons are GPL-2.0-only, Amanda is GPL, and Kiki is CC0 (see `data/blocksets/supertuxkart/`). It is installed as separate files under `share/vexed/blocksets/supertuxkart/` rather than built into the program, and the game offers the set only when those files are present. 
