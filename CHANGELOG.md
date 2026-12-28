# Changelog

Every release of Wakeisle is listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions are numbered X.Y.Z following [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.8.0] - 2026-12-28

Versions 0.6.0 and 0.7.0 were never published, so if you come from 0.5.0, their changes below are new to you too: you can drag the island aside, and it can make way for the mouse.

### Added

- **Walking speed** in the settings: how fast the island walks back to the centre after you dragged it aside.
- **Match what is behind** in the settings: the eye, the text and the glow of the island take their colour from the window under it. The colour always stays light enough to read on black, plain windows give a soft white or grey, and it fades slowly from one to the next. Choosing a colour turns it off.

### Changed

- Dragged aside, the island no longer crawls back to the centre. It walks home like living goo, slowly and never the same way twice. It feels around for a hold, and the strands that stick to the top edge pull its weight along, stretch, get thin and tear. Then it drops into its place. With keep awake off, it does so in its sleep.

## [0.7.0] - 2026-12-27

### Added

- Drag the island aside and it stays where you drop it while the mouse is near the top of the screen. When the mouse has left, the island climbs to the top edge, crawls back to the centre, and drops into its place.

### Changed

- **Make way for the mouse** is now an experiment, and off unless you turn it on in the settings. When it is off, the island opens when you point at it.

### Fixed

- With **Make way for the mouse** on, the island came when it was called, then fled from the mouse again. It now stays until the mouse leaves it, and opens at once if the mouse comes right back.

## [0.6.0] - 2026-12-27

### Changed

- The island makes way for the mouse. When you point at it, it pulls itself up into the top edge as goo that parts around the mouse, and clicks reach what was behind it, such as the close button of a tab. Hold the mouse at the very top edge for a moment to bring the island back, ready to click. To have it open when you point at it, as before, turn off **Make way for the mouse** in the settings.
- With keep awake off, the island now sleepwalks through its idle animation. Its eye is thrown open when it hits the top edge, looks around in full colour, nods off, and is fast asleep again when it drops.

## [0.5.0] - 2026-12-26

### Changed

- Last Light is a new scene: a journey outwards through space that never ends. It starts at a single street lamp in Cairo. The lights of the Nile appear, the sun rises over Egypt, and the Earth shrinks to a ball. The Moon, the Sun and the planets pass by, then stars and glowing clouds, the Milky Way, other galaxies, and the web that all galaxies form. At the end the whole universe is one point of light, which turns out to be the street lamp in Cairo. One round takes a little over two minutes. Nothing collides any more.
- The **Wreckage** slider of Last Light is now called **Stars and galaxies**.

## [0.4.1] - 2026-12-26

### Fixed

- Block World could freeze after some minutes. As it covers the whole screen, the whole PC seemed frozen. When it looked almost exactly along the edge of a block, one line of sight went back and forth forever.
- If a screensaver ever freezes for another reason, Wakeisle notices it within about ten seconds, closes it, and starts again with keep awake still on. The log then says what it was doing.

### Added

- The log now also says how much memory Wakeisle uses whenever a screensaver ends.

## [0.4.0] - 2026-12-26

### Changed

- Last Light is drawn anew. Two Earths with mountains, woods, clouds and lit towns drift slowly together and collide. Their pieces fly in all directions, then return around the glowing core and make a new Earth from both. Its seams cool, its clouds come back, and the next Earth is already on its way.
- Block World now leads from land to land. After about a minute of sunshine it reaches a rain forest, then a desert at sunset, a village under the moon, snowy mountains and misty autumn woods. Each has its own weather, plants, houses, people and animals. The sun casts shadows.
- The idle animation no longer travels around the screen. The island melts, clings to the top edge, gathers into a heavy drop and falls back into its shape. In **Settings** it is called **Cling to the top edge**.

### Fixed

- With keep awake off, the resting island had an empty space next to the closed eye. It is now just wide enough for the eye.

## [0.3.0] - 2026-12-26

### Added

- Pixel Town, a screensaver in pixel art: an endless street in an old town at night, with walkers, guards, a market stall, a tavern, a forge and a potion shop. The moon crosses the sky, and each time the evening takes on another colour.
- Block World, a screensaver made of cubes: a slow flight over hills, woods and water, past villages with torches, villagers and animals. All of it is made while it plays, so it never repeats.
- A new idle animation, **Slide around the screen**. The resting island sinks into the top edge, slides once around the screen as a black drop, and falls back into its place. It is now the default, also if you had **Match the screensaver** or **Glide** before. You can choose another one under **Idle animation** in **Settings**.

### Changed

- The island always sits in the middle of the top edge. Dragging moves it to another monitor.
- After each lap, the eye and the text of the island swap sides and change their height a little, to protect OLED screens.
- With **Dim when still** on, the coloured glow around the island goes out while it rests.
- Last Light is a new scene: two Earths circle each other, collide, melt into one and cool into a new world.

### Removed

- The Glide animation. The new one takes its place.

## [0.2.0] - 2026-12-23

### Added

- Idle animations. Every 45 seconds the resting island plays a short animation and settles in a slightly different place, so its lights do not wear one spot of an OLED screen. By default it opens into a tiny version of your screensaver. In **Settings**, **Idle animation** offers any of the nine scenes, three simple ones (Glide, Breathe and Look around), or none.

### Changed

- With no animation, or with animation effects turned off in Windows, the resting island moves further than before, and more often.

## [0.1.1] - 2026-12-23

### Fixed

- **Hide when still** now hides the island completely. Before, a thin black strip and the coloured glow around it stayed at the top of the screen, and a glow that stays in one place can wear an OLED screen. Touch the top edge where the island was to bring it back.

## [0.1.0] - 2026-12-23

### Added

- Six screensavers. Four follow the seasons: Spring (petals and butterflies), Summer (a sun crossing the sea, then fireflies), Fall (leaves on the wind) and Winter (snow and ice crystals). Last Light is the end of a world, on repeat: a black sun swallows the wreckage around it, collapses, and is born again somewhere else. Christmas is a tree of coloured lights turning in the snow.
- On a laptop, every screensaver can show how full the battery is and whether it is charging. It is on by default, and **Battery** in the options of each screensaver turns it off. A PC without a battery does not show the option.
- Fonts: choose any installed font for the island, and another one for each screensaver.
- Island colour: pick one of seven colours, or any colour on a slider. The text, the eye, the buttons and the glow around the island all follow it.

### Changed

- The main page of the panel shows the nine screensavers in a grid.
- The words on the small island use the island colour. Before, some of them were white.

## [0.0.1] - 2026-12-21

First release, for Windows 10 and 11 (64-bit).

### Added

- A small island at the top of the screen that keeps the screen on with one click, whichever app is in front.
- Timers: no limit, 30 minutes, 1 hour, 2 hours or a custom length.
- Three screensavers made for OLED screens: Matrix, Drift and Aurora. Each can show the time, the date and your own message, and nothing on them stays in one place.
- The screensaver starts by itself after 1, 5, 10 or 30 minutes away, covers every monitor, and never starts over a full-screen app or the lock screen.
- The island dims or hides when it is not in use, and hides while a full-screen app is in front.
- Drag to move, keyboard control, a notification area icon, and an option to start with Windows.
- Commands: `--start`, `--stop`, `--screensaver`, `--quit`, `--debug`.
- A log file for finding problems, with a detailed mode in Settings.

[Unreleased]: https://github.com/MohabMostafa/wakeisle/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/MohabMostafa/wakeisle/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/MohabMostafa/wakeisle/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/MohabMostafa/wakeisle/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/MohabMostafa/wakeisle/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/MohabMostafa/wakeisle/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/MohabMostafa/wakeisle/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/MohabMostafa/wakeisle/compare/v0.0.1...v0.1.0
[0.0.1]: https://github.com/MohabMostafa/wakeisle/releases/tag/v0.0.1
