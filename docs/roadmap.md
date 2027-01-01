# Plinth — Roadmap

> **Status:** MVP in progress — Windows first.
> This document holds the vision, the decisions, the phases and the open debates. It is not a
> build plan: each phase is planned one at a time in its own document before any code, and
> tracked as a task on the project board.

---

## Vision

A desktop app that turns a **small ultrawide touchscreen (~12") under the monitor** into a
control panel for PC games: a **touch peripheral**, in the same family as a macro keypad (Razer
Tartarus) or a macro mouse, built to make playing more enjoyable. It takes Stream Deck's
interaction model (folders, multi actions, states, gestures, profiles) as its reference, and
differs in form factor, game awareness and declarative templates.

Games: **World of Warcraft first**, **Star Citizen second**.

Differentiators versus the competition (GameGlass, Touch Portal, Macro Deck…):

- **Ultrawide-under-the-monitor** form factor.
- **Game-aware**: templates bind to game actions resolved from the game's keybinds, or to
  literal keys and macros.
- **Tablet-style multi-page** navigation (swipe), plus folders that open on top and close with
  back/home.
- **Configurable sidebar** for right-/left-handed use, with a **lock** against accidental
  page changes.
- **Declarative, community-authored** templates.
- **Free**.

---

## Decisions made

| Topic | Decision |
|---|---|
| **Model** | Personal project + portfolio piece. The app is free for non-commercial use and is not sold. Later, once it works well, the author may sell **their own templates** (from a store of the author's own or an existing marketplace, linked from the README) and take donations (a "buy me a coffee" style button in the repo). Anyone can write their own templates. |
| **MVP platform** | **Windows.** Development happens on a Mac; testing on a Windows machine. Linux is the last phase, after the MVP release. |
| **MVP game** | **World of Warcraft** (a game the author plays; with literal keys and macros it is useful without parsing its keybinds). |
| **Second game** | **Star Citizen** (a passionate community, tons of keybinds, official live data). Its keybind adapter already exists. |
| **Stack** | **Rust + Tauri**. Frontend in **React + TypeScript** with **Framer Motion** for animations. Systems core in **Rust**. |
| **Template format** | **YAML** as the authoring format, **with a JSON Schema as the contract/source of truth**. |
| **Template bindings** | A button binds to a **semantic game action** (resolved from the game's real keybinds) **or to a literal key or macro** (a finite key sequence). A binding is a finite, bounded plan of steps: keys, game actions, panel actions and waits. Templates never run commands or programs. |
| **Game detection (MVP)** | **Manual selection**. Since 2026-12-28 an application can have a template of its own, which comes up while it is in front. |
| **Security** | A human gesture on the panel fires one finite, bounded plan; nothing fires without one. Data the game or the system exposes may be read and shown, never acted on. Never touch the game's memory, never write its files. See [Non-negotiable rules](#non-negotiable-rules). |
| **"Store" v0** | A GitHub repository with Pull Requests. Zero backend. |

### Why this stack (rationale, in brief)

- A React/TS frontend leverages the developer's strengths (fullstack/mobile, TS, React Native,
  Vue). A Rust core deepens the *rare, differentiating* skill for that profile (systems).
- A genuinely **ambitious** Rust+Tauri project (cross-platform input, focus handling) tells a
  story of **depth**, not repetition.
- React opens the natural door to a future mobile version (React → React Native).

### Alternatives discarded

- **gpui-kit** (Longbridge, on Zed's GPUI) as the UI layer — evaluated 2026-11-20 and discarded:
  its documentation confirms neither touch input nor a non-activating window (the one hard
  requirement of the panel), it shipped six releases between 2026-10-12 and 2026-11-16, and it
  means giving up React.
- **`tauri-plugin-single-instance`** for keeping Plinth to one instance — evaluated 2026-12-06
  (2.5.5, maintained in `tauri-apps/plugins-workspace`) and discarded: it works, but brings a new
  crate, `tokio` and, on Linux, `zbus`, and what it adds over a named mutex, handing the second
  instance's arguments to the first, Plinth does not use. Plinth keeps its own `SingleInstance`
  port, so switching to the plugin one day is one more adapter in `plinth-tauri`.

---

## Anti-cheat and fair play

The line is the same for every game: Plinth behaves like a hardware macro device, never like a bot.

**Star Citizen — Easy Anti-Cheat (EAC):**

- ✅ **Allowed**: external input emulation (sending keys). It's what VoiceAttack, Joystick
  Gremlin (listed as compatible), remappers, and a Stream Deck plugin for SC that existed for
  years with this same architecture all do.
- ❌ **Forbidden (ban / login block)**: altering the game's files or reading/editing its memory.

**World of Warcraft:**

- One tap → one finite key sequence: the same model as hardware macro keypads (Razer Tartarus)
  and macro mice, which WoW players have used for years.
- This rests on **practice** — the author's years of using hardware macros in WoW without issue —
  **not on a checked policy text**. Blizzard's own policy on input macros has not been verified
  against a primary source.

---

## Non-negotiable rules

1. **No key without a human gesture.** Every keystroke starts with a human gesture on the panel
   (tap, long press, double tap, a finger held down). A gesture may fire a sequence, hold keys or
   repeat them; what is held or repeated stops when the user stops it (lifting the finger,
   another gesture, or closing Plinth) and when the template changes, on its own too, as the user
   goes from one application to another (2026-12-28). Nothing is ever fired by game state, or by
   which application is in front.
2. **Read and show, never act on readings.** The panel may show data the game exposes,
   including what an addon the user installed writes through the game's own addon API (logs,
   saved variables), and data of the system Plinth reads itself (the time, the CPU load, the
   memory in use). What a widget shows is a reading too. A reading may choose what a key shows,
   including which action the next human gesture fires; it never fires one.
3. **Never touch the game's memory or write its files.** Plinth only injects input. Settings the
   user changes themself — Star Citizen's `USER.cfg`, WoW's display mode — are setup steps, not
   something Plinth does. Reading the game's own keybind configuration read-only is allowed (that
   is how semantic actions are resolved). An interface the game publishes for other programs to
   read (a telemetry stream, a documented shared memory such as Assetto Corsa's, a local API) is a
   reading, not touching its memory.
4. **Closed catalog for templates.** Templates may only describe panel actions, catalog game
   actions, literal keys, named launchers, sequences of these, widgets by name, with settings of a
   closed set of types, and sources of data from Plinth's closed catalog; a template never carries a
   path or a command. Launchers are defined by the user or shipped by Plinth, and the user can hide
   them. Widgets are shipped by Plinth. Schema validation stays fully offline — the HTTP `$ref`
   resolvers are disabled so a community template can never trigger a network request.

---

## MVP scope

> **Framing.** No game is the core: the core is the game-agnostic desktop base. World of Warcraft
> is the **first vertical** and Star Citizen the second; both sit on top of that generic core and
> reuse all of its work. Keeping the core free of game-specific logic is guaranteed by **interface
> design**, not by build order.
>
> **Center of gravity.** Content is cheap: once the logic exists, adding a button or a template
> is trivial. The real risk and value concentrate in the **input layer**: keeping the touch panel
> from **stealing keyboard focus** from the game while delivering the keystroke. On Windows that
> means a window that never activates (`WS_EX_NOACTIVATE`). That's where the project is won or
> lost.

The MVP is **World of Warcraft on Windows**: phases 0–4 below.

**Included:**

- Engine + declarative format (YAML/Schema) + Windows input-delivery layer (`SendInput`).
- **A single game: World of Warcraft.**
- Template bindings to **literal keys and macros**.
- **Multi-page UI** with swipe (left/right) and pleasant animation.
- **Configurable sidebar** left/right (right-/left-handed).
- **Lock** in the sidebar that blocks page changes by default (use case: firing abilities in
  combat without accidentally switching pages). The template can say, button by button, what the
  lock stops, and whether a swipe still changes page.
- **Manual** game selection.
- **1–2 real WoW templates** the developer actually uses.
- A borderless, always-on-top window on the touchscreen display, **without stealing focus** from
  the game.
- Packaging, documentation, license and the public repository.

**Excluded (later phases or parked):** Star Citizen and live data (phase 5), Linux (phase 6),
macOS, semantic binding for WoW, everything under [Parked / future](#parked--future).

**Platforms:** Windows first; Linux in phase 6; macOS parked. The engine selects the input-delivery
implementation for the running OS.

---

## Base architecture

Guiding principle: **the core is independent of the UI framework.** If the visual layer changed
tomorrow, the engine stands.

```
UI / render (React + Framer Motion, inside Tauri)
   · swipe between pages · sidebar · lock · animations
   · does NOT send keys: it only describes intent
        │  (Tauri commands / invoke)
        ▼
CORE (Rust)
   · Template validation against JSON Schema (+ clear errors)
   · Closed action catalog  ← security boundary
   · Per-game adapter (action → key, from the game's keybinds)
   · Literal keys/macros (finite key sequences)
   · Per-OS input dispatch (Win / Linux / macOS)
   · Runtime: current page, lock state, focus handling
```

**Three action categories, separated by design:**

- **Game actions** → a semantic action, resolved to keys from the game's real keybinds; they send
  keys to the game through the OS input layer.
- **Literal keys** → a key, a chord (`shift+1`) or a short macro (up to 16 steps) written in the
  template. They send exactly those keys, without the catalog or a game adapter, and hold nothing
  but key codes.
- **App actions** → navigate pages, toggle the lock, switch the sidebar side, quit. They **never
  touch the game**; they live inside the engine and are safe by definition.

**Live data** (phase 5) is read-only and display-only: it flows from an official source to the UI
and never reaches the input layer.

**On YAML:** kept as the authoring format because it's readable, supports comments, and produces
clean *diffs* in Pull Requests (the v0 store). But the decision that really matters is the
**versioned JSON Schema** as the contract; the surface format is almost a detail.

---

## Phases

The order retires risk first; the flashy parts come after.

| Phase | Content | Platform |
|---|---|---|
| 0 | Focus test (R1) with `spike_win.exe` against WoW, key `M` | Windows |
| 1 | Minimal `plinth-tauri`: borderless, always-on-top, non-activating window with one button wired to `execute_action`; repeats the focus test with the real window | Windows |
| 2 | UI: swipe pages, left/right sidebar, lock | Windows |
| 3 | WoW: literal keys and macros in templates, 1–2 real templates, manual game selection | Windows |
| 4 | Packaging, docs, license, public repo — **end of MVP** | Windows |
| 5 | Star Citizen as second game: semantic actions from its real keybinds, live data | Windows |
| 6 | Linux: uinput + Hyprland, reusing the validated work | Linux |

What each phase proves:

- **0**: Clicking the spike window while WoW has focus leaves WoW as the foreground window, and the key sent (`M`, code 50) opens the world map. The result is recorded in `docs/status.md`.
- **1**: A real Tauri window behaves like the spike: clicking its button keeps WoW focused and the key reaches the game through `execute_action`.
- **2**: Pages change by swipe with animation, the sidebar switches sides and is remembered, and with the lock engaged a swipe does not change page by default.
- **3**: A template can bind a button to a literal key or key sequence, and the author plays WoW with 1–2 real templates, choosing the game by hand.
- **4**: Someone else can install Plinth on Windows from a published package, the license is decided and in the repo, and the repository is public. It does not take community templates yet (see [Open decisions](#open-decisions)).
- **5**: `keybinds_sc` resolves actions from a real exported Star Citizen layout, a real Star Citizen template is in use, and at least one live value from an official source is shown on the panel without ever firing an action.
- **6**: The panel runs on Linux delivering keys through `input_uinput`, and the focus test passes on Hyprland or with the layer-shell fallback.

---

## Parked / future

> Where the months go to die. Documented so it isn't lost, but **not** MVP.

- **Visual template editor** (GameGlass "Forge" style). The first part is done (2026-12-30): what each button
  does, its name and its place, and since 2026-12-31 how it looks, also in each of its states, the pages and the
  folders of the template, its theme and its backgrounds, in [Plinth settings](using-plinth.md#buttons-1). There too a
  template is [made, given a title and deleted](using-plinth.md#templates).
- **In-app template browser / marketplace**.
- **Semantic binding for WoW**: resolving WoW actions from its keybind files (format unverified).
- **macOS support** for the input layer (`CGEventPost` would need the Accessibility permission).
- **Client-server architecture (the fantasy item):** a server on the PC + a mobile/tablet app
  that reuses the React UI (→ React Native) and sends actions to the server, which fires the
  keystroke on the PC. The current architecture would already allow it (the UI only sends intent;
  that boundary could become a network boundary). **Not a priority:** the priority is the PC with
  the touchscreen. Decided 2026-11-23: the mobile app would use React Native with **Reanimated**
  and **Gesture Handler** for animations and gestures (Motion, used by the panel, is web-only); the
  panel's Zustand store and its adapters are the parts that could be reused.

---

## Open decisions

- **License → DECIDED (2026-11-26): source-available, non-commercial (PolyForm Noncommercial).**
  - **What it means.** The repository goes public in phase 4. Anyone can read Plinth, use it for
    free and learn from it, but no third party may sell it or make money with it. That is the
    owner's intent: *"free for the community, but no one profits from my work"*. A public repo
    still gives the portfolio its value (the code, its tests and its architecture can be read);
    what is given up is the OSI "open source" label and some contributors, a small cost next to
    that.
  - **Why non-commercial first.** Loosening a license later is easy while the author holds all
    the copyright; tightening it is not, since code already published under a permissive license
    stays permissive for whoever copied it.
  - **Code contributions closed for now.** The author shapes the project alone until it has a
    solid base; the README says so. Staying the sole author keeps both options open: relicensing,
    and selling the author's own templates.
  - **When contributions open**, contributors sign a CLA, so the author can still relicense; a
    contribution without one belongs to its author and would block that.
  - **To check in phase 4, from the primary source:**
    - the current version of PolyForm Noncommercial and its exact text;
    - that it stops third parties from selling templates or services built on Plinth;
    - how templates written by others are licensed, since a template is its author's own YAML
      file, not Plinth's code.
- **Community templates → DECIDED (2026-11-26): accepted, but only once the format is frozen.**
  - **When.** The v0 store (this repository taking templates through Pull Requests) opens after
    the MVP works and the template format is frozen as schema version `"1"`.
  - **Why.** The aim is that no template written by someone else breaks because the author later
    changes the format.
  - **What has to be settled before the freeze.** Everything a template can declare:
    - pages and layout;
    - styles (the `theme` tokens);
    - images;
    - animations;
    - and anything else the template author would write in the YAML.
  - **After the freeze** (proposed):
    - within schema version `"1"`, changes are only additive (a new optional field, a new
      token);
    - a change that would break an existing template needs a new schema version, and the loader
      keeps reading the previous one.
  - **Still to settle:** where the freeze goes among the phases. It comes after phase 4 and
    before the store opens; it is settled when it is planned. Until then the format is in
    development: see [Format status](templates.md#format-status).
- **The template of an application → DECIDED (2026-12-28): it follows the window in front.**
  - **The idea.** The user gives an application a template, and the panel shows it while that
    application is in front, the way a Stream Deck profile follows the active application. On
    leaving, the template the user chose comes back; what is saved never changes for this.
  - **It replaces the parked game auto-detection.**
  - **How it was settled:**
    - the user says which application a template goes with, on their computer
      (`applications.json`); a template never names a program;
    - Plinth reads which window is in front and the file name of its program, never its memory;
    - the taskbar, the tray, the Start menu, Alt+Tab and Plinth's own windows are not leaving;
    - a locked panel keeps its template.
- **Launch programs from a key → DECIDED (2026-12-09): a template names a launcher; being built.**
  - **The idea.** A key opens an application or a link (Discord, Steam, the browser…), as a
    Stream Deck does.
  - **The rule.** Non-negotiable rule 4 now says that a template may name a launcher and never
    carries a path or a command. A community template still can never run anything of its own
    on the machine of whoever imports it: a name only opens what that user's launchers say.
  - **How it keeps that guarantee:** a button writes `action: "app.launch:<name>"`. What each
    name opens lives in `launchers.json`, next to `prefs.json`, which the user writes and Plinth
    reads, at startup and with `Reload templates`. Plinth writes it only when the user imports a
    Stream Deck profile whose keys open links or programs: the window lists each one with exactly
    what it opens, and with **Import** they are added after what the file has, shown only if the
    user ticked them, one by one. A launcher that is not defined, or that the user hides, is not
    on the panel: its button is not drawn and its cells stay empty.
  - **Done:** `app.launch:<name>` on a tap, a long press, a double tap and in the sidebar;
    `launchers.json`; a launcher that is not defined or hidden is not on the panel. Opening one
    brings its application to the front.
  - **For the editor:** a screen to show, hide, order, add and remove launchers; and a key
    showing the program's own icon, taken from the executable itself (`SHGetFileInfo` /
    `ExtractIconEx`). Until then the icon comes from the template.
- **Domain and trademark.** Verify availability of `plinth` (`.gg` / `.app` / `.io`) and
  trademark registration (USPTO / EUIPO) for software. No apparent conflict with control
  software, but the check is pending.

---

## Competitive reference

- **GameGlass** (gameglass.gg): the closest reference. Freemium + subscription. Its value is the
  "shards" library and the community, not the code. Has a visual editor and a mobile app.
- **Touch Portal / Macro Deck / Elgato Virtual Stream Deck**: variants of a software deck.
- **Corsair Xeneon Edge**: ultrawide-under-the-monitor display hardware → the form factor exists
  in hardware.
- **Razer Tartarus / macro mice**: hardware that sends key sequences on one press → the precedent
  for Plinth's macro model, used for years by WoW players.
- **VoiceAttack / remappers**: heavily used in the SC community → a signal of real appetite for
  input tools in that audience.
