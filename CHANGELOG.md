# Changelog

Every release of Wakeisle is listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions are numbered X.Y.Z following [Semantic Versioning](https://semver.org/).

## [Unreleased]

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

[Unreleased]: https://github.com/MohabMostafa/wakeisle/compare/v0.0.1...HEAD
[0.0.1]: https://github.com/MohabMostafa/wakeisle/releases/tag/v0.0.1
