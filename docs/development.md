# Development

Plinth is a Rust workspace with a React and TypeScript interface inside Tauri. This page is about building
it, testing it, measuring it and releasing it. How it is put together is in
[Architecture](architecture.md).

- [What you need](#what-you-need)
- [Run it](#run-it)
- [Test it](#test-it)
- [What GitHub checks](#what-github-checks)
- [The real panel on Windows](#the-real-panel-on-windows)
- [Measure a template](#measure-a-template)
- [The Storybook](#the-storybook)
- [Texts and languages](#texts-and-languages)
- [Release it](#release-it)
- [Commits](#commits)
- [More](#more)

## What you need

On Windows:

- Rust stable with the MSVC toolchain.
- Visual Studio 2022 Build Tools, with *Desktop development with C++*.
- Node 24 LTS and pnpm 10.28.0.

Then install the interface's dependencies:

```bash
pnpm --dir ui install
```

## Run it

On macOS the keys are only logged.

```bash
pnpm --dir ui dev                # terminal 1: Vite dev server on http://localhost:5173
cargo run -p plinth-tauri        # terminal 2: the panel window
```

## Test it

```bash
cargo test --workspace --features plinth-application/testing   # Rust tests
./scripts/fitness.sh                                           # architecture boundaries (bash)
pnpm --dir ui test                                             # Vitest and the Storybook stories
pnpm --dir ui exec playwright install chromium                 # once, for the e2e tests
pnpm --dir ui e2e                                              # Playwright e2e
cargo test -p plinth-infra uinput -- --ignored                 # real uinput test (Linux, needs /dev/uinput)
```

## What GitHub checks

Two workflows run on every push, to any branch:

- [`CI`](../.github/workflows/ci.yml): formatting, Clippy and the Rust tests of the portable crates on Linux,
  where it compiles again the brain of each widget and compares it with the versioned one; and the interface
  tests, Vitest and Playwright, on Windows.
- [`Windows`](../.github/workflows/windows.yml): Clippy, all the Rust tests and the architecture boundaries,
  on Windows. It also opens the real panel and presses its keys with a mouse and a finger, with a Notepad in
  front of it, and it runs the installer and the uninstaller, and checks when they delete the user's data.

The pictures of the real panel stay a week with each run, as `real-panel-` and the name of the part,
for anyone with a GitHub account.

## The real panel on Windows

The tests that open the real panel need a build of their own, with the `test-mode` feature, that is never in
the installer. It keeps its settings, templates and launchers in the folder `PLINTH_TEST_DIR` names instead of
yours, and closes with the program that started it.

**They take over the computer.** They open windows, move the mouse and press keys, and the last one locks your
session, so outside GitHub they only start if you say so. They also open Plinth as it is published, on your
data: close yours first.

The computer of GitHub has a single display, so `PLINTH_TEST_DISPLAYS` makes up two of it for what keeps the
windows off the panel: `panel=0,0,1024,300;main=0,300,1024,468`, the corner, the width and the height of each.
The panel counts as full screen on the first, wherever its window is.

In PowerShell, from the root:

```powershell
pnpm --dir ui build
cargo build -p plinth-tauri --features custom-protocol
Copy-Item target/debug/plinth-tauri.exe target/debug/plinth-normal.exe
cargo build -p plinth-tauri --features custom-protocol,test-mode
$env:PLINTH_TAKES_OVER_THIS_PC = 1; pnpm --dir ui e2e:real
```

## Measure a template

To know what a template costs on your own display and graphics card, measure it with a Plinth apart. Yours
stays open, with nothing of it touched, but the other covers the panel meanwhile.

```powershell
pnpm --dir ui build
cargo build --release -p plinth-tauri --features custom-protocol,test-mode
pnpm --dir ui measure --template path/to/a/template --seconds 60   # a folder or a .yaml; Ctrl+C stops it
```

It opens on the display and with the key size of your settings. To change that:

- `--display` opens it on another display.
- `--motion reduced` measures it with Reduce motion.
- `--pictures balanced` or `--pictures performance` measures it with that choice of Moving pictures.
- `--windows-off on` measures it while it keeps windows off the panel, which moves yours off that display.
- `--out` leaves the figures and the pictures in another folder.
- `--hidden` minimizes it first, to see what it costs while nobody sees it. It takes no pictures.

It prints the processor and graphics card it used and how much of the picture changes. The figures and two
pictures stay in `target/real-panel/`. It sends no key, opens no application, moves no mouse and takes no
focus.

**Give it a minute,** so that what moves goes round several times. What it used comes from the cycles of the processor.
Where Windows does not say them, `counted` is `time` in `result.json`: that goes in steps of 15.6 ms, and in a few
seconds a cheap template can read 0.

What the two radars of Night Shift cost beside the texts they replaced has its own command, which builds Plinth and
then covers the panel for some four minutes. It says so before it starts, and ends with three lines, and
one more if they cost over a point in some turns and not in others:

```powershell
node ui/scripts/measure-radars.mjs
```

With `--paces` it measures them at ten moves each second and still too, with the rest of Night Shift as it is: some
eight minutes. A script does it in the page of the Plinth that is measured (`PLINTH_TEST_SCRIPT`, a file that only a
test build reads), since Plinth has one pace.

What the templates with pictures that move cost beside each other, in turns, has one too. It measures Night Shift,
Contraband and Contraband Dev, or the folders it is given, and covers the panel for some six minutes:

```powershell
node ui/scripts/measure-templates.mjs
```

## The Storybook

It shows the design system: every component under each theme, the tones, the token reference and an
introduction. It is published from `main` at
[thenullstackdeveloper.github.io/plinth](https://thenullstackdeveloper.github.io/plinth/).

```bash
pnpm --dir ui storybook                                        # browse the components
```

The pictures of these pages come from its stories. Draw them again when the interface changes:

```bash
pnpm --dir ui build-storybook
node ui/scripts/doc-pictures.mjs --write settings   # or desktop, import, niebla; all of them without a name
```

## Texts and languages

What Plinth says is never written where it is shown: a test fails if it is. How the pieces fit is in
[Languages](architecture.md#languages).

### Add a text

1. In a page, add it to `ui/src/texts/en/`, as text or as a function if it carries a name or a number. In
   Rust, add a variant to `Label` in `crates/plinth-tauri/src/say/labels.rs`.
2. Build: every language that lacks it is an error. Write it there.
3. A text with a value gets its example in `ui/src/texts/cases.ts`, which checks no language forgets it.

Write whole sentences. Never join pieces, and never compare a text to decide something.

### Add a language

1. Copy `ui/src/texts/en/` to a folder named as the language, translate it and add it to `CATALOGUES`.
2. Do the same with `crates/plinth-tauri/src/say/en.rs`.
3. Add it to `UiLanguage` in Rust and to `LANGUAGES` in the interface, with the name its speakers use.

How each language speaks, its words and how to correct one are in [Translating Plinth](translating.md).

`PLINTH_TEST_LANGUAGE=es-ES,en-US` stands for the languages of Windows in a test build. While its folder has a
file called `hold-the-bin`, nothing goes to the Recycle Bin, as while Windows asks.

## Release it

### The installer

On Windows:

```bash
pnpm --dir ui release            # builds the interface, then the NSIS installer
pnpm --dir ui release --no-bundle  # the program only, without an installer
```

The installer ends up in `target/release/bundle/nsis/`.

What Plinth adds to the one Tauri makes is in `crates/plinth-tauri/windows/hooks.nsh`. Only Windows can run it:
`scripts/windows/check-installer.ps1` tries it on GitHub.

The same job shows what the folders of `desktop/` and `contraband/` and the installer weigh. Each folder is advised
to weigh 4 MB at most, as its pictures hardly compress: over it the job warns, and does not fail. That of
`contraband/` weighs 5.0 MB, and stays so on purpose. `contraband-dev/`, a reference template, weighs 4.0 MB and is
not installed.

### The third-party notices

Before a release, check that they match the dependencies:

```bash
scripts/third-party-notices.sh --check   # fails if THIRD-PARTY-NOTICES.md is out of date
scripts/third-party-notices.sh           # regenerates it
```

The script needs [cargo-about](https://github.com/EmbarkStudios/cargo-about)
(`cargo install cargo-about --locked`), Node and pnpm. It also lists the icons copied into `assets/icons/`,
with their licences.

### The icons a template can name

| Collection | Folder | Licence | What is copied |
|---|---|---|---|
| [Lucide](https://lucide.dev) 1.84.0 | `assets/icons/lucide/` | ISC and MIT | All of it, 2151 SVG files as they are |
| [game-icons.net](https://game-icons.net) | `assets/icons/game-icons/<author>/` | CC BY 3.0 | 4180 icons, all but its `badges/`, as they are at commit `82d948812bfe3f269ef8f731dcdb07b08160edc4` |

- `crates/plinth-infra/build.rs` embeds both in the program, so any template can name them: `lucide:<name>`,
  `game:<folder>/<name>`. The built-in `desktop/` and `v-rising/` do, and have no image files.
- A game-icons.net icon is drawn without its black square. A `LICENSE` credits each author's folder.
- Those icons stay under their own licences, not Plinth's.

### The app icon

The one of the installer, the executable and the tray. `assets/icons/plinth/` holds it: an original drawing
under Plinth's licence, not a third-party one. The Tauri CLI makes every size from `plinth.svg`:

```bash
pnpm --dir ui exec tauri icon ../assets/icons/plinth/plinth.svg -o ../target/app-icon   # -o is relative to ui/; target/ is git-ignored
cp target/app-icon/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.ico,icon.icns} crates/plinth-tauri/icons/
```

**Always pass `-o` with a folder outside `crates/`.** Without it, the command also writes Android, iOS and
Windows Store icons into `crates/plinth-tauri/icons/`. The second line copies the six files Plinth uses.

## Commits

They follow [Conventional Commits](https://www.conventionalcommits.org/). Enable the local hook that checks
them, once per clone:

```bash
git config core.hooksPath .githooks
```

## More

- [Architecture](architecture.md): the layers, the ports and the rules that keep them apart.
- [Project status](status.md): what is done and what has been tested.
- [Roadmap](roadmap.md): the vision, the decisions and the phases.
- [Input on Linux](input-linux.md): uinput, focus and anti-cheat.
- [Hyprland rules](hyprland-rules.md): how the panel is set up there.
