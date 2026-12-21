<div align="center">

<img src="assets/wakeisle.png" width="88" alt="">

# Wakeisle

A tiny island at the top of your screen that keeps Windows awake.

[Download](https://github.com/MohabMostafa/wakeisle/releases/latest) · [Changelog](CHANGELOG.md) · [Report a problem](https://github.com/MohabMostafa/wakeisle/issues/new/choose)

<img src="docs/wake.gif" width="420" alt="The island opens, Keep me awake is clicked, and the eye opens">

</div>

Click **Keep me awake** and your screen stays on, whichever app is in front. Click **Stop** and everything goes back to normal.

If you leave the PC, Wakeisle can cover the screen with a screensaver that is safe for OLED displays.

- **One file.** No installer, no account, no internet connection.
- **Light.** It uses no processor time while the island is still, and about 10 MB of memory.
- **Honest.** It uses the official Windows power request. It does not fake key presses or mouse movement.

<img src="docs/panel.png" alt="The panel with timers, the Stop button and three screensavers, next to the Matrix options">

## Get it

1. Download `wakeisle.exe` from the [latest release](https://github.com/MohabMostafa/wakeisle/releases/latest).
2. Put it anywhere you like and open it.

Needs 64-bit Windows 10 or 11.

**Windows may show "Windows protected your PC".** The file is not signed with a paid certificate, so Windows does not know it yet. Choose **More info**, then **Run anyway**. To check that your copy is the one built from this source code, compare its checksum with the `.sha256` file in the release:

```powershell
Get-FileHash .\wakeisle.exe
```

With the [GitHub CLI](https://cli.github.com) you can also verify where it was built:

```powershell
gh attestation verify .\wakeisle.exe --repo MohabMostafa/wakeisle
```

## Use it

| To | Do this |
| --- | --- |
| Keep the screen on | Point at the island and click **Keep me awake** |
| Set a timer or choose a screensaver | Click the arrow, or open Wakeisle a second time |
| Move the island | Drag it along the top edge, also to another monitor |
| Start the screensaver now | **Start now** in the panel, or right-click the island |
| End the screensaver | Press a key, click, or move the mouse |
| Use only the keyboard | Open Wakeisle a second time, then Tab, arrows, Enter and Escape |

The screen can still turn off if you press the power button, close the lid, or lock the PC.

### Screensavers

<img src="docs/savers.png" alt="Matrix, Drift and Aurora">

OLED screens can wear unevenly when the same pixels stay lit, so nothing here holds still. In Matrix, the clock and message form out of the rain, wash away, and return somewhere else. In Drift and Aurora, the text moves slowly, fades out and comes back in a new place.

The time, the date and your own message can be turned on or off for each one.

A moving screensaver lowers the risk of uneven wear. It cannot rule it out, and turning the display off is still the best protection when you do not need it on.

### Commands

A second `wakeisle.exe` passes its request to the one that is already running, which is useful for shortcuts and scripts.

| Command | What it does |
| --- | --- |
| `--start` | Keep the screen on |
| `--stop` | Stop |
| `--screensaver` | Start the screensaver |
| `--quit` | Quit |
| `--debug` | Write a detailed log for this run |

## Good to know

- **Work PCs.** If your organisation sets its own screensaver or lock through a policy, that policy wins, and Wakeisle tells you so in the panel.
- **Remote Desktop.** The screen of the remote PC is kept on, not the one in front of you.
- **Screen readers.** The panel works with the keyboard, but does not describe itself to screen readers yet.
- **Languages.** The app is in English. Messages can be in any language, and dates follow your Windows settings.

## When something goes wrong

Open **Settings** in the panel, turn on **Detailed log**, repeat what went wrong, then choose **Open log folder** and attach `wakeisle.log` to a [new report](https://github.com/MohabMostafa/wakeisle/issues/new/choose).

The log holds version numbers, screen sizes, settings changes and errors. It does not hold your messages, window titles or the names of other apps. It stays on your PC unless you send it.

| What | Where |
| --- | --- |
| Settings | `%APPDATA%\Wakeisle\settings.txt` |
| Logs | `%LOCALAPPDATA%\Wakeisle\logs` |

To remove Wakeisle, turn off **Start with Windows**, quit it, and delete the file and those two folders.

## Build it

With [Rust](https://rustup.rs) and the Visual Studio C++ build tools:

```powershell
cargo build --release
cargo test
```

The island, its animation and the screensavers in `src` know nothing about Windows and are tested on Linux too. Everything specific to Windows is in `src/win`. `prototype/index.html` is the design the app follows, and opens in any browser.

`wakeisle --snapshot FOLDER` draws every screen to PNG files, which is how the pictures above were made.

### Releasing

1. Change `version` in `Cargo.toml` and add a section for it to `CHANGELOG.md`.
2. Tag the commit `vX.Y.Z` and push the tag.
3. GitHub builds and tests the program, then prepares a draft release. Try that file, then publish the draft.

## License

[MIT](LICENSE). Wakeisle is an independent project and is not affiliated with Apple, Microsoft or Warner Bros.
