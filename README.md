<div align="center">

<img src="assets/icon/png/icon-256.png" alt="R-BMS icon" width="96" />

# R-BMS

**A BMS rhythm-game player in Rust — reference-accurate judgment, beatoraja-compatible skins, difficulty tables, courses and online rankings.**

[Download](https://github.com/B-HS/R-BMS/releases/latest) · [Website](https://bms.hyuns.uk) · [Controls](#controls) · [Development](#development)

</div>

![R-BMS — song select with the default skin](docs/assets/screenshot-select.jpg)

R-BMS reimplements the play loop of a GPL-3.0 reference implementation (beatoraja) in Rust. Judgment windows, gauges and TOTAL scaling follow the reference source, the play clock is the audio actually played, and keys are judged at the instant they arrive. It is one native binary — no JVM, no runtime to install — with its own score server and website at [bms.hyuns.uk](https://bms.hyuns.uk).

## Features

- **Play** — 5K / 7K / 9K (pop'n) / 10K / 14K, LN / CN / HCN, mines, BGA, MIRROR / RANDOM / S-RANDOM and friends, hi-speed with green number and KEEP GREEN NUMBER, lane cover, lift, HIDDEN+, SCRATCH AUTO, playback rate 50–200% (runs off 100% are not recorded), a restart without leaving the play screen. FLIP and BATTLE for the lanes, NO MINE, BPM GUIDE and JUDGE AREA are options, off by default
- **Background video** — H.264 (mp4) and MPEG-1 (mpg) play out of the box; wmv, avi, webm and other codecs play when [`ffmpeg`](https://ffmpeg.org) is installed
- **Judgment** — reference windows per mode or LR2's (JUDGE RULE), `#RANK` / `#DEFEXRANK`, FAST / SLOW as words or as an indicator that closes in as you play well, inside PGREAT too from a number of ms you set, judge offset with AUTO ADJUST, LR2-style key and pad debounce, the delay of the output device (AirPods and other Bluetooth devices) taken out of the clock on macOS
- **Gauges and lamps** — ASSIST EASY to HAZARD with TOTAL scaling, clear lamps with ASSIST grades for SCRATCH AUTO clears, a lamp split in two when an assisted clear is on a stronger gauge than your own, DJ LEVEL and EX score, GRADE GAUGE for a single chart on a dan gauge, which can carry over to the next chart (not recorded)
- **Difficulty tables** — the 発狂BMS難易度表 built in, Stella and Satellite fetched from their origin, nested folders, charts you don't own shown dimmed with a link to their download
- **Courses** — GENOSIDE 2018 dan courses (SP and DP) built in, table courses, a course gauge you choose (LR2 / beatoraja / IIDX), dans awarded on the website
- **Song select** — an IIDX-style list with grade badges and thumbnails, notes per second (average and peak), NOTES RADAR (NOTES, PEAK, SCRATCH, SOF-LAN, CHARGE, CHORD), your best and last five runs, score targets, the IR ranking of a chart opened by holding a blue key, and what you played and improved today on one screen
- **Settings that follow the chart** — presets of hi-speed, covers, gauge and arrangement switched by key mode, BPM and level and shared as a line of text; hi-speed and judge offset remembered per chart; VOLUME MATCH, which plays every chart at a similar loudness. Presets start empty and the other two ship off. `/` finds any setting by its name
- **Skins** — a monochrome default skin for every screen, beatoraja `.luaskin` and JSON skins unmodified, a live SKIN menu with colours, opacities and offsets, export of an adjusted pack. The play screen names the folder the chart was picked in, the run's gauge, arrangement and assists, and the notes per second
- **Window and frame rate** — windowed, borderless or exclusive full screen up to 3840x2160; full screen on macOS is eligible for Game Mode. The player spaces its own frames, up to 480 a second, instead of being held to the display's refresh (macOS hands out about two frames a refresh, some 220 a second on a 120 Hz display); vsync and a frame-rate readout are settings, both off by default. Notes are drawn at the refresh they will be seen at, so they move evenly in a window too
- **Languages** — the whole player in English, Korean and Japanese, picked from your system or in Settings
- **Online** — sign in, every run you play by hand kept and sent, rankings, ghosts, replays, settings sync, folders made on the site, AI reports
- **Skill rating** — one number from your best 30 charts of the difficulty tables, a player ranking by it on the website, and two folders in the player: the charts it counts and the ones that would raise it most
- **Rivals** — with the target on RIVAL the score difference follows the rival's own run note by note when they uploaded its replay; the song select and the website tell you when a rival passes your score
- **Online match** — rooms of up to 8 players by code or from the public list, random matching on a chart everyone owns, one start for all, live standings over the play field and a shared result; ranked by EX score. The match server is not open yet, so for now `F10` only says that there is none
- **Other players and rankings** — import lamps and best scores from an LR2 or beatoraja score file (read only, never sent), and send your runs to [Bokutachi](https://boku.tachi.ac) with your own API key (off by default)
- **Discord** — shows R-BMS, the chart and the course you are on in your Discord status (can be turned off)
- **Replays and practice** — every run replayable with its seed and options, play a replay's lane layout yourself with it as your ghost, pick a lane layout by hand and watch it scroll at your own speed before playing it (kept as a RANDOM run), capture the layout of a run on its result and play it again, analysis with seek and per-note timing, a practice panel for slices that can loop one without stopping and shows how early, late and even each pass was, and a second page of graphs on the result: the score against your target over the chart and the timing of every note

![R-BMS — the default play skin](docs/assets/screenshot-play.jpg)

## Install

Download the latest release from [Releases](https://github.com/B-HS/R-BMS/releases/latest).

- **macOS** (Apple silicon and Intel) — open `R-BMS-macos-universal.dmg` and drag **R-BMS** into Applications. Signed and notarized. While a notification banner is over the game, macOS holds it to the display's refresh rate; a Focus that silences notifications avoids that.
- **Windows** — unzip `rbms-windows-x64.zip` and run `rbms-player.exe`. Not code-signed yet, so SmartScreen asks once.

On first run, press `O` on the song select, choose `+ ADD FOLDER`, pick your song folder and press `Esc` to scan. Settings, scores and replays live in `~/.config/rbms/` (`%USERPROFILE%\.config\rbms\` on Windows).

To play online, press `Tab` → NETWORK and sign in (or register) — the server address is set already. Runs kept before signing in are sent once you do. The walkthrough is at [bms.hyuns.uk/guide](https://bms.hyuns.uk/guide).

## Controls

Press `H` on the song select for every key as it is set right now. All keys are rebindable on keyboard and controller (`F5`), on a screen that draws the lanes and the keyboard with what each key does: a control or a shortcut takes one key or two held together, and ESC can be given to a controller button.

| Key | Song select | Play |
| --- | --- | --- |
| ↑ ↓ / → Enter / ← Esc | Move / open or play / back | Hi-speed / — / leave (result if you hit a note) |
| START (`A`) / SELECT (`W`) held | Option panels | With the turntable or keys: lane cover, lift, hi-speed |
| Blue key held (keys 2 4 6, `S` `D` on the keyboard) | IR ranking of the chart | — |
| `J` | Play the layout of a record or ranking row | Watching a replay: play its layout |
| START and SELECT held together for a second and let go, then START / SELECT | — | Restart on a new arrangement / on the same one |
| `Y` | Pick a lane layout or a captured one, preview it and play it | — |
| `P` | Presets | On the result: capture the run's lane layout for `Y` |
| `T` | Difficulty tables | On the result: the other page of graphs |
| `U` | What you played today, and on other days | — |
| `Tab` | Settings (LANGUAGE is the first row of DISPLAY) | — |
| `F8` / `F12` / `F5` | Play menu / skin menu / key config | — |
| `O` / `R` / `/` | Song folders / records / search (in Settings, the play menu and the skin menu `/` finds a setting) | — |
| `F4` | Practice: a slice of the chart, once or in a LOOP | — |
| `F6` | Fetch every difficulty table, your folders and the rating folders again | — |
| `F7` | Save a screenshot to `Pictures/R-BMS`, on any screen but the key config | The same |
| `F10` | Online match (the server is not open yet) | — |
| `9` / `0` | — | Judge offset −1 / +1 ms |

Lanes follow the reference keyboard layout: 7K `Z S X D C F V` with `LShift` / `LCtrl` for the turntable; 14K adds `M K , L . ; /` with `RShift` / `RCtrl`.

<details>
<summary>Command line</summary>

```sh
rbms-player [SONG_FOLDER | CHART] [options]
```

With no argument the player opens the remembered song folder, then `RBMS_SONGS`, otherwise an empty library. A single chart plays on autoplay unless `--interactive` is given. Options: `--interactive` `--auto` `--hispeed F` `--gauge NAME` `--lift F` `--sc-left` `--sc-auto` `--keys Z,S,X,...` `--skin file.ron` `--font file.ttf` `--table URL` `--keyconfig path.ron` `--replay file.ron` `--timing-csv file` `--server URL` `--player ID`; `--help` and `--version` print and exit. On macOS the binary is `/Applications/R-BMS.app/Contents/MacOS/rbms-player`. With `RBMS_FRAME_LOG=frames.csv` in the environment the player writes where each frame's time went when it closes.

</details>

## Development

```sh
cargo run --release -p rbms-player -- /path/to/songs
cargo test --workspace --no-fail-fast --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo run -p rbms-cli -- skin-dump assets/skins/rbms-default --strict --frames 120
```

Rust 1.95 (`rust-toolchain.toml`). The workspace splits into chart parsing, judgment, audio, rendering (wgpu), the Lua skin runtime, the score store, IR, tables, courses and downloads under `crates/`, with the player and a headless CLI under `apps/`. The score server and website live in [`web/`](web/) (Next.js, Drizzle + MySQL, deployed on Vercel):

```sh
cd web && bun install && bun run dev
bun run verify
```

Architecture, decisions and the reference parity ledger are in [docs/](docs/README.md) (Korean) — start with [docs/HANDOFF.md](docs/HANDOFF.md). Play options in detail: [docs/play-options.md](docs/play-options.md); skins: [docs/skin.md](docs/skin.md). Releases are cut by hand with the `release` workflow into a draft ([docs/ci-release.md](docs/ci-release.md)).

## License

[GPL-3.0-or-later](LICENSE). The play logic is a clean-room Rust port of a GPL-3.0 reference implementation. Third-party notices for bundled software (OpenH264, Inter and the Rust dependencies) are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
