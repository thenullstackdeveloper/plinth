<p align="center">
  <img src="crates/plinth-tauri/icons/128x128.png" width="96" alt="Plinth's icon">
</p>

<h1 align="center">Plinth</h1>

<p align="center">
  A touchscreen control panel for PC games.<br>
  Tap a button and its keys go to the game, which never loses the keyboard.
</p>

<p align="center">
  <a href="https://github.com/thenullstackdeveloper/plinth/releases/latest"><img src="https://img.shields.io/github/v/release/thenullstackdeveloper/plinth" alt="Latest release"></a>
  <a href="https://github.com/thenullstackdeveloper/plinth/actions/workflows/ci.yml"><img src="https://github.com/thenullstackdeveloper/plinth/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="#install-windows"><img src="https://img.shields.io/badge/platform-Windows-0078D6" alt="Platform: Windows"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-PolyForm%20Noncommercial-blue" alt="Licence: PolyForm Noncommercial"></a>
</p>

[![«Niebla», a template for Enshrouded: a big Return to base key with a bonfire, six keys with drawings of a map, a journal, an anvil, a backpack, a character and skills, a clock, and a misty landscape behind them](docs/images/niebla.jpg)](https://thenullstackdeveloper.github.io/plinth/?path=/story/views-panel--niebla)

[«Niebla»](https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference/niebla),
a template for Enshrouded, on a 1920 × 480 touch screen. It is an unofficial fan template, not
affiliated with Keen Games, and does not come with Plinth. **Click the picture to see it move.**

## What it does

A strip of big buttons for a small, wide touch screen under the monitor: like a macro keypad or a Stream
Deck, but made for playing.

- **It never steals the focus.** The panel is a borderless window that stays on top without ever being
  activated, so the game keeps the keyboard while you tap.
- **Pages and folders.** Swipe between pages as on a tablet, and open folders for the rest.
- **A sidebar with a lock,** on either side, so a swipe in the middle of a fight does not change the page. The
  template decides what the lock stops: the swipe, and each button.
- **Templates.** A plain text file decides what each button does: a key, a chord such as `Shift+1`, a
  sequence, a key that stays down or repeats, a program to open, or a reading to show. Write one, or share it.
- **A template for each game.** Give an application its own, and the panel shows it while you use it.
- **Nothing gets lost under it.** On a screen of its own, it sends the windows that open there to your main one.
- **Any display.** It fills a whole screen or is a small window. Unplug its screen and it moves to the main one;
  connect it again and it goes back.

It was made with **World of Warcraft** first and tested in it, with the mouse and with a finger. Star Citizen
comes next, and then Linux.

## Install (Windows)

1. Download the installer, the file ending in `-setup.exe`, from
   [the latest release](https://github.com/thenullstackdeveloper/plinth/releases/latest).
2. Run it. It is not signed, so Windows shows *"Windows protected your PC"*: click **More info**, then
   **Run anyway**.
3. Accept the licence and finish. It installs for your user only, without administrator rights, and downloads
   Microsoft Edge WebView2 if Windows 10 or 11 does not have it already.

To remove it, uninstall **Plinth** in *Settings → Apps*. Your templates and preferences stay in
`%APPDATA%\plinth`, unless you tick **Delete the application data**. Installing never deletes them.

## First steps

1. **Open Plinth** from the Start menu. The panel appears as a small window, with a template for everyday use.
2. **Put it on your screen.** Click Plinth's icon next to the clock, open **Settings…**, click your screen on
   the map of [**Plinth settings**](docs/using-plinth.md#plinth-settings) and choose **Full screen**.
3. **Pick a template** in **Template**, at the top of that window. One is for V Rising; the rest work with any program.
4. **Tap a button** with the game in front, in a borderless window mode.

Is your touch screen new? [Set it up in Windows first](docs/using-plinth.md#using-a-touch-screen).

## What Plinth never does

It behaves like a hardware macro keypad, never like a bot:

- **No key without a gesture** of yours on the panel. Nothing is triggered by what happens in the game.
- **It never acts on what it reads.** The time or the CPU load can change what a key shows, not press it.
- **It never touches the game:** not its memory, not its files. It only sends keys, as a keyboard would.
- **Templates carry no commands** and no paths to programs, and opening one never uses the network.

[The four rules, in full](docs/using-plinth.md#what-plinth-never-does).

## How it is built

- **Rust, with a hexagonal architecture.** The domain and the use cases know nothing of Windows, Tauri or the
  interface, and a script fails the build if they ever depend on them. See [Architecture](docs/architecture.md).
- **Tauri 2, with React and TypeScript,** for a window Windows never activates. The interface only sends
  intentions, never keys.
- **A design system of its own.** Themes are design tokens, checked for contrast, and every component lives in a
  [public Storybook](https://thenullstackdeveloper.github.io/plinth/).
- **Tested as it is used.** Besides the tests of the core and the interface, every push opens the real panel on
  Windows and presses its keys with a mouse and a finger. See [Development](docs/development.md).

## Documentation

- **To use it:** [Using Plinth](docs/using-plinth.md), the panel, its settings and touch screens.
- **To make it yours:** change its keys in [Plinth settings](docs/using-plinth.md#buttons-1), or read
  [Your templates](docs/your-templates.md), then [the template format](docs/templates.md),
  which can still change, and [its themes](docs/theming.md). Or make one
  [with an AI assistant](docs/your-templates.md#with-an-ai-assistant).
- **In your language:** Plinth speaks ten, the one of your Windows or the one you pick.
  [Correct one](docs/translating.md) if it could read better.
- **To see how it works:** [Development](docs/development.md), [Architecture](docs/architecture.md),
  [the status](docs/status.md) and [the roadmap](docs/roadmap.md).

## Licence and contributions

You may use, copy and change Plinth for free for any non-commercial purpose: playing, hobby projects, study,
research, or inside a charity, school or public institution. Nobody may sell it or use it to make money. A
template you write is your own file, not part of Plinth's code.

The licence is **PolyForm Noncommercial 1.0.0**: source-available, not "open source" in the OSI sense. The exact
terms are in [LICENSE](LICENSE), and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) lists the software of other
authors, under their own licences. Both come with the installed program.

Plinth is not accepting code contributions for now: its author is shaping it alone until it has a solid base.
Community templates will be welcome once the template format is stable.
