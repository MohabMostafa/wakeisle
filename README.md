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

<img src="docs/panel.png" alt="The panel with timers, the Stop button and eleven screensavers, next to the settings with another font and colour">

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
| Click something behind the island | Drag the island aside. When the mouse leaves the top of the screen, it pulls itself back to the centre on strands of goo |
| Set a timer or choose a screensaver | Click the arrow, or open Wakeisle a second time |
| Move the island to another monitor | Drag it there. Its place is the middle of the top edge |
| Change the font, colour, idle animation or walking speed of the island | Click the arrow, then the sliders button |
| Change a screensaver, its font or its text | Choose it in the panel, then click its options button |
| Start the screensaver now | **Start now** in the panel, or right-click the island |
| End the screensaver | Press a key, click, or move the mouse |
| Use only the keyboard | Open Wakeisle a second time, then Tab, arrows, Enter and Escape |

The screen can still turn off if you press the power button, close the lid, or lock the PC.

### Screensavers

<img src="docs/savers.png" alt="The eleven screensavers: Matrix, Drift, Aurora, Spring, Summer, Fall, Winter, Last Light, Christmas, Pixel Town and Block World">

| Screensaver | What it shows |
| --- | --- |
| Matrix | Rain that writes the time and your message |
| Drift | Only the text, gliding slowly |
| Aurora | Ribbons of light |
| Spring | Petals, blossoms and butterflies |
| Summer | A sun crossing the sea, then fireflies at night |
| Fall | Leaves on the wind |
| Winter | Snow and ice crystals |
| Last Light | A journey outwards that never ends: from a street lamp in Cairo to Egypt, the Earth, the planets, the stars, the Milky Way and the whole universe, which turns out to be the lamp where it began |
| Christmas | A tree of coloured lights turning in the snow |
| Pixel Town | An old town at night in pixel art, with people going about their evening |
| Block World | A flight over a world of cubes, from sunny meadows into rain, desert, night, snow and autumn woods, each with its own people and animals |

OLED screens can wear unevenly when the same pixels stay lit, so nothing here holds still. Pixel Town and Block World fill the whole screen, so they never stop moving. Pixel Town plays at night and stays dim. In Block World the sun does shine, for about a minute out of every six, under a deep blue sky. The other nine leave most of the screen black. In Matrix, the clock and message form out of the rain, wash away, and return somewhere else. In all the others, the text moves slowly, fades out and comes back in a new place.

The time, the date, your own message and, on a laptop, the battery can be turned on or off for each one. Each can also use any font installed on your PC. In Matrix, the font applies to the message and the date, because the clock is made of rain.

A moving screensaver lowers the risk of uneven wear. It cannot rule it out, and turning the display off is still the best protection when you do not need it on.

### The island on OLED screens

The resting island dims after a few seconds. Every 45 seconds it melts into black goo that clings to the top edge, gathers into a heavy drop, and falls back into its shape. After that its eye and its text swap sides and sit a little higher or lower, so that nothing stays lit in one spot. Clicks go through the goo, and pointing at the island's place ends the animation at once. **Idle animation** in the settings offers other animations, or none. **Hide when still** goes further and leaves nothing on the screen until you touch the top edge.

### Drag it aside

If the island covers something you need, drag it aside. It stays there while the mouse is near the top of the screen. When the mouse has left, the island melts and walks home as living goo: it feels around for a hold, sticks to the top edge, and pulls itself along on strands that stretch and tear. It never walks the same way twice. **Walking speed** in the settings makes it slower or faster. If Windows is set to show no animations, the island returns at once.

### Make way for the mouse (experimental)

Turn this on in the settings, and the island melts into the top edge as soon as you point at it, so that you can click what is behind it, such as the close button of a tab. Hold the mouse at the very top edge for a moment to call the island back. It then stays open until the mouse leaves it.

### Match what is behind

Turn this on in the settings, and the eye, the text and the glow take their colour from the window under the island. Twice a second, Wakeisle looks at a small strip of the screen to the left and right of the island and works out one colour from it. The picture is never saved or sent anywhere. While this is off, which is the default, Wakeisle does not look at the screen at all.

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

The log holds version numbers, screen sizes, settings changes and errors. With **Match what is behind** turned on, a detailed log also holds the colour the island took. It does not hold your messages, window titles or the names of other apps. It stays on your PC unless you send it.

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

The island, its animation and the screensavers in `src` know nothing about Windows and are tested on Linux too. Everything specific to Windows is in `src/win`. `prototype/index.html` is the original design of the island and the first three screensavers, and opens in any browser.

`wakeisle --snapshot FOLDER` draws every screen to PNG files, which is how the pictures above were made.

### Releasing

1. Change `version` in `Cargo.toml` and add a section for it to `CHANGELOG.md`.
2. Tag the commit `vX.Y.Z` and push the tag.
3. GitHub builds and tests the program, then prepares a draft release. Try that file, then publish the draft.

## License

[MIT](LICENSE). Wakeisle is an independent project and is not affiliated with Apple, Microsoft, Mojang or Warner Bros.
