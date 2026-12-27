# Plinth

A touchscreen control panel for PC games, made for a small ultrawide touchscreen sitting under
the monitor. Tap a button and Plinth sends its keys to the game, without ever taking the
keyboard away from it.

[![«Niebla», a template for Enshrouded: a big Return to base key with a bonfire, six keys with drawings of a map, a journal, an anvil, a backpack, a character and skills, a clock, and a misty landscape behind them](docs/images/niebla.jpg)](https://thenullstackdeveloper.github.io/plinth/?path=/story/views-panel--niebla)

[«Niebla»](https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference/niebla),
a template for Enshrouded, on a 1920 × 480 touch screen. It is an unofficial fan template, not
affiliated with Keen Games, and does not come with Plinth. Click the picture to see it move.

## What it is

Plinth is a strip of big buttons, in the same family as a macro keypad or a Stream Deck, but
built for gaming:

- **Pages you swipe**, like a tablet, instead of a fixed grid with folders.
- **A sidebar** on the left or the right, for either hand, with a **lock** so a swipe in the
  middle of a fight never changes the page. The template decides what the lock stops: the swipe,
  and each button.
- **Templates** decide what every button does: a single key, a chord such as `Shift+1`, or a
  short sequence of keys. A template is a plain text file you can write and share.
- **It never steals focus.** The panel is a borderless window that stays on top and is never
  activated, so the game keeps the keyboard while you tap. It can fill a whole display, such as a
  small touch screen next to the main one.

The first game is **World of Warcraft**; Star Citizen comes next. Plinth runs on **Windows** and
is free for non-commercial use.

## Install (Windows)

1. Open the repository's **Releases** page on GitHub and download the installer, the file whose
   name ends in `-setup.exe`.
2. Run it. The installer is not signed, so Windows SmartScreen shows *"Windows protected your
   PC"*. Click **More info**, then **Run anyway**.
3. Accept the licence and finish. Plinth installs for your user only, so it does not ask for
   administrator rights. If Microsoft Edge WebView2 is missing (Windows 10 and 11 already have
   it), the installer downloads it.
4. Start **Plinth** from the Start menu.

The installation folder holds `LICENSE` and `THIRD-PARTY-NOTICES.md` next to the program.

**Uninstall** from *Settings → Apps*: find Plinth in the list and choose **Uninstall**. Your
templates and preferences live in `%APPDATA%\plinth`; delete that folder too if you want them
gone.

## Using the panel

Tap a button and its keys go to the game; swipe to change page. The icon in the Windows notification
area picks the template, opens **Plinth settings** and closes Plinth, and its **Templates** menu has
`Open templates folder`, where yours go. How the panel, its settings and a touch screen work is in
[Using Plinth](docs/using-plinth.md).

## Templates

A template, a plain text file, decides what every button does. Plinth comes with one for everyday use,
one to try every kind of button, and others for V Rising and World of Warcraft. You can also copy one and
change it, import a Stream Deck profile, or make one with an AI assistant:
[Your templates](docs/your-templates.md) explains how, and [The template format](docs/templates.md) has
every field.

## What Plinth never does

Plinth behaves like a hardware macro keypad, never like a bot:

1. **No key without a gesture.** Every keystroke starts with a person's gesture on the panel: a
   tap, a long press, a double tap. Nothing is triggered by what happens in the game.
2. **It never acts on what it reads.** The panel shows data Plinth reads itself (the time, the
   CPU load, the memory in use) and may one day show data a game officially exposes, but a
   reading only changes what a key displays and which keys its next tap sends; it never fires an
   action.
3. **It never touches the game.** Plinth does not read or change the game's memory and does
   not write its files. It only sends keys, as a keyboard would.
4. **Templates can only press keys and name launchers.** A template can describe panel actions,
   named game actions, literal keys and the name of a launcher, nothing else: it never carries a
   command or a path to a program. What a launcher opens is yours (or comes with Plinth), and you
   can hide it. Templates are checked fully offline, so opening one never makes a network request.

## Status

Version 0.38.0: the minimum viable product on Windows, with the Desktop template by default
and the World of Warcraft ones built in, the template format in development; it freezes before
community templates open ([`docs/templates.md`](docs/templates.md)), templates you can add, reload and debug from the
tray, the panel on the display of your choice, full screen or as a window, following that
display when it is connected or removed, and keys that fill the screen or keep a fixed size.
The panel,
its pages, the sidebar, the lock and the templates have been tested on Windows against World of
Warcraft with the mouse; touch with a finger is still to be confirmed. Next come Star Citizen
and then Linux.

- [Project status](docs/status.md): what is done and what has been tested.
- [Roadmap](docs/roadmap.md): the vision, the decisions and the phases.

## Development

Plinth is a Rust workspace with a React and TypeScript interface inside Tauri. On Windows you
need Rust stable with the MSVC toolchain, Visual Studio 2022 Build Tools (*Desktop development
with C++*), Node 24 LTS and pnpm 10.28.0.

```bash
pnpm --dir ui install
cargo test --workspace --features plinth-application/testing   # Rust tests
./scripts/fitness.sh                                           # architecture boundaries (bash)
pnpm --dir ui test                                             # Vitest and the Storybook stories
pnpm --dir ui exec playwright install chromium                 # once, for the e2e tests
pnpm --dir ui e2e                                              # Playwright e2e
pnpm --dir ui storybook                                        # browse the components
cargo test -p plinth-infra -- --ignored                        # real uinput test (Linux, needs /dev/uinput)
```

GitHub runs these checks on every push, to any branch, in two workflows:

- [`CI`](.github/workflows/ci.yml): formatting, Clippy and the Rust tests of the portable crates
  on Linux, and the interface tests, Vitest and Playwright, on Windows.
- [`Windows`](.github/workflows/windows.yml): Clippy, all the Rust tests and the architecture
  boundaries, on Windows. It also opens the real panel and presses its keys with a mouse and a
  finger, with a Notepad in front of it. The pictures it takes stay a week with each run, as
  `real-panel`, for anyone with a GitHub account.

Those last tests need a build of their own, with the `test-mode` feature, that is never in the
installer: it keeps its settings, templates and launchers in the folder `PLINTH_TEST_DIR` names
instead of yours, and closes with the program that started it. They open windows, move the mouse
and press keys, and the last one locks your session, so outside GitHub they only start if you say
so. They also open Plinth as it is
published, on your data, so close yours first (PowerShell, from the root):

```powershell
pnpm --dir ui build
cargo build -p plinth-tauri --features custom-protocol
Copy-Item target/debug/plinth-tauri.exe target/debug/plinth-normal.exe
cargo build -p plinth-tauri --features custom-protocol,test-mode
$env:PLINTH_TAKES_OVER_THIS_PC = 1; pnpm --dir ui e2e:real
```

To know what a template costs on your own display and graphics card, measure it with a Plinth
apart. Yours stays open, with nothing of it touched, but the other covers the panel meanwhile:

```powershell
pnpm --dir ui build
cargo build --release -p plinth-tauri --features custom-protocol,test-mode
pnpm --dir ui measure --template path/to/a/template --seconds 60   # a folder or a .yaml; Ctrl+C stops it
```

It opens on the display and with the key size of your settings (`--display` for another one,
`--motion reduced` for Reduce motion, `--hidden` to minimize it first and see what it costs while
nobody sees it, without pictures), and prints the processor and graphics card it used and how
much of the picture changes. It sends no key, opens no application, moves no mouse and takes no
focus. The figures and two pictures stay in `target/real-panel/`. Windows counts the processor in
steps of 15.6 ms, so give it a minute: in a few seconds a cheap template can read 0.

The design system, with every component under each theme, the tones, the token reference and
an introduction, is published from `main` as a Storybook:
[thenullstackdeveloper.github.io/plinth](https://thenullstackdeveloper.github.io/plinth/).

Run the panel in development (on macOS the keys are only logged):

```bash
pnpm --dir ui dev                # terminal 1: Vite dev server on http://localhost:5173
cargo run -p plinth-tauri        # terminal 2: the panel window
```

Build the installer, on Windows:

```bash
pnpm --dir ui release            # builds the interface, then the NSIS installer
pnpm --dir ui release --no-bundle  # the program only, without an installer
```

The installer ends up in `target/release/bundle/nsis/`.

Before a release, check that the third-party licence notices match the dependencies:

```bash
scripts/third-party-notices.sh --check   # fails if THIRD-PARTY-NOTICES.md is out of date
scripts/third-party-notices.sh           # regenerates it
```

The script needs [cargo-about](https://github.com/EmbarkStudios/cargo-about)
(`cargo install cargo-about --locked`), Node and pnpm. It also lists the icons copied into
`assets/icons/`, with their licences: the whole of [Lucide](https://lucide.dev) 1.84.0 in
`assets/icons/lucide/` (ISC and MIT), its 2151 SVG files as they are, and the 4180 icons of
[game-icons.net](https://game-icons.net) in `assets/icons/game-icons/<author>/` (CC BY 3.0), all
but its `badges/`, as they are at commit `82d948812bfe3f269ef8f731dcdb07b08160edc4`, with a
`LICENSE` that credits each author's folder. `crates/plinth-infra/build.rs` embeds both in the
program, so any template can name them (`lucide:<name>`, `game:<folder>/<name>`); a
game-icons.net icon is drawn without its black square. Those icons stay under their own
licences, not Plinth's. `assets/icons/plinth/` is different: it holds Plinth's own app icon, an
original drawing under Plinth's licence, not a third-party one.

The built-in `desktop/` and `v-rising/` name their icons and have no image files.

The app icon (installer, executable and tray) is generated from `assets/icons/plinth/plinth.svg`
with the Tauri CLI. Always pass `-o` with a folder outside `crates/`: without it, the command
also writes Android, iOS and Windows Store icons into `crates/plinth-tauri/icons/`. Then copy the
six files Plinth uses:

```bash
pnpm --dir ui exec tauri icon ../assets/icons/plinth/plinth.svg -o ../target/app-icon   # -o is relative to ui/; target/ is git-ignored
cp target/app-icon/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.ico,icon.icns} crates/plinth-tauri/icons/
```

Commits follow [Conventional Commits](https://www.conventionalcommits.org/). Enable the local
hook that checks them, once per clone:

```bash
git config core.hooksPath .githooks
```

More documentation:

- [Architecture](docs/architecture.md)
- [Input on Linux (uinput, focus, anti-cheat)](docs/input-linux.md)
- [Hyprland rules (panel setup)](docs/hyprland-rules.md)

## Contributing

Plinth is not accepting code contributions for now: its author is shaping the project alone
until it has a solid base. Community templates will be welcome once the template format is
stable.

## License

Plinth is released under the **PolyForm Noncommercial 1.0.0** licence. In plain words:

- You may use, copy and change Plinth for free for any non-commercial purpose: playing,
  hobby projects, study, research, or inside a charity, school or public institution.
- Nobody may sell Plinth or use it to make money.
- It is source-available, not "open source" in the OSI sense.
- A template you write is your own YAML file, not part of Plinth's code.

The exact terms are in [LICENSE](LICENSE). Plinth includes software by other authors under their
own licences, listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
