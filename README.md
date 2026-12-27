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

The panel opens as a 900×300 window near the top-left corner of the main display, until you
choose another place in **Plinth settings**. Run the game in a borderless mode (in World of
Warcraft: *System → Graphics → Display Mode → Windowed (Fullscreen)*), which is how Plinth is
tested.

- **Buttons.** A tap sends the button's keys to the window that has the keyboard, which is the
  game. One tap is one finite sequence of keys: nothing repeats and nothing fires on its own.
  The shortcuts of the built-in `desktop/` template are those of Windows in English; an app
  whose shortcuts are translated, such as Notepad in Spanish, may use others.
- **Pages.** Swipe left or right, with a finger or by dragging with the mouse, to change page.
  A swipe can start anywhere on the page, even on a button, without pressing it. At the first
  or last page the panel springs back.
- **Sidebar.**
  - **The strip at the top** shows where you are: one dot per page, the current one
    highlighted, or a counter like `3/12` when there are too many. It only informs; touching it
    does nothing.
  - **Lock** stops page changes and the panel's `Quit` by default; a template can change that
    button by button, locking a key or leaving a page button working. While it is engaged the
    button reads **Unlock**.
  - **Mouse**, in Plinth's templates, keeps the mouse off the panel or lets it in: the same
    choice as **Keep the mouse off the panel** in **Plinth settings**, and each shows what the
    other did. It looks pressed while the mouse is kept off. A template can still have a button
    with `app.switch_sidebar`, which moves the sidebar to the other edge; Plinth's own templates
    leave that to **Sidebar side** in **Plinth settings**.
  - **Quit** asks first, then closes Plinth (not while locked, unless the template allows it).
- **Tray icon.** Plinth has an icon in the Windows notification area:
  - **Templates** lists the templates that come with Plinth under **Built-in** and yours under
    **My templates**. Pick one to switch the panel to it; the active one has a check mark, and
    Plinth opens with it next time. A template that does not load is listed as
    `name (invalid)`: pick it and the panel shows a card with the reason, while it keeps the
    template it had. The card also shows when Plinth starts and your last template does not load:
    Plinth opens its default one. **Close** dismisses the card.
  - **Reload templates**, in the same submenu, reads both folders again, so a template you have
    just added or fixed is listed without restarting Plinth.
  - **Open templates folder** opens your templates folder in the Explorer, and creates it if it
    does not exist yet.
  - **Settings…** opens **Plinth settings**, an ordinary window.
  - **Quit** always closes Plinth, even while the panel is locked.
- **One Plinth at a time.** Launching Plinth while it is already open does nothing: the new one
  closes at once, without a window or a second panel. If Plinth does not start, look in the Task
  Manager for a Plinth still running in the background, and end it.
- **Plinth settings.** A window for the mouse, made for your main display. At the top,
  **Template** shows the one on the panel and changes it, with the same templates as the tray's
  menu and the same marks; one that does not load or fit is refused, and the panel keeps its
  own. If the one you chose is not on the panel, because its display is missing or it no longer
  loads, a line says so. A template you have just added is listed when you come back to the
  window. On the left, **Where the panel goes** draws your displays as Windows arranges them,
  each with the name and the resolution Windows gives it (`DISPLAY2` when it has no name) and
  the main one marked. Click one to put the panel there, and choose in **Show as** whether it
  fills that display (**Full screen**, the way a touch screen is used) or is the 900×300 window
  on it (**Window**), which is how Plinth starts the first time, on the main display; if you
  change which display is the main one, that window goes with it. Under the map, a line says
  where the panel is now and your panel is drawn small, as it looks there with the settings
  chosen; it is only to look at. A change applies at once and Plinth opens there next time. If
  that display is not connected, or none of your templates fits it, the panel is a window on the
  main display, a line under the map says so, and your choice is kept. Why a change was refused
  is read at the foot of the window.
- **Keep the mouse off the panel.** Also in **Plinth settings**, and on by default: while
  the panel is full screen on a display that is not the main one, the mouse stops at the panel's
  edge and slides along it instead of going in, and a finger still presses the buttons. As a
  window, or full screen on the main display, the mouse goes in as usual. Turn it off to let the
  mouse in, or touch **Mouse** in the sidebar of Plinth's templates: both change the same choice,
  it applies at once and is kept for next time.
- **Sidebar side.** Also in **Plinth settings**: **Left** or **Right**. The first time Plinth
  starts, the template's `default_side` decides; after that the side saved last does, whether it
  was chosen here or with a button with `app.switch_sidebar`, even after picking another template.
  A change applies at once and is kept for next time.
- **Layout.** Also in **Plinth settings**: **Fill screen**, the default, stretches the buttons
  of the page until they cover the whole panel, and their icon and text grow with them;
  **Fixed keys** draws every button as a square key of one size, centred, with the empty keys
  showing. A change applies at once and is kept for next time. It is never refused.
- **Key size.** Also in **Plinth settings**: **Small** (64 pixels, the default), **Medium**
  (80) or **Large** (96). It is only for **Fixed keys**, where it is the side of every key:
  **Fill screen**, the default layout, sizes the keys itself, down to 64 pixels, so there none
  of the three can be picked and yours is kept. Bigger keys are easier to hit with a finger,
  smaller ones let more of them fit. A change applies at once and is kept for next time. A
  template whose theme asks for bigger keys keeps them. If your size does not fit with the
  template on screen, the keys take the largest of the smaller ones that does, the same for
  every page and folder of the template, and yours comes back where it fits: with another
  template or on another display. The sizes that do not fit cannot be picked, the one your keys
  have is the one marked, and a line says so; pick the marked one to keep it for good. Another
  line under **Key size** says how many rows, and keys in a row, fit your panel, such as «Your
  panel fits up to 3 rows × 8 keys», with keys of 64 pixels in **Fill screen** and of the size
  they have now in **Fixed keys**. It is counted with the default theme: a guide to how big a
  page can be. A template with a theme of its own, with other key, gap or sidebar sizes, may
  fit a different grid. The importer still splits a big Stream Deck profile into pages of at
  most 4 rows of 10 keys, whatever the line says. The guide for making a template with an
  assistant asks for it.
- **Animations.** Also in **Plinth settings**: **Always animate**, the default, slides the page
  across and zooms into a folder and out of it, and shrinks a key a little while it is held when
  the template asks for it, even when Windows asks for less motion; **Follow Windows** does so
  only while Windows' **Animation effects** are on (Settings › Accessibility › Visual effects),
  and fades instead while they are off; **Reduce motion** always fades, and a held key keeps its
  size. A line under it says what the choice does. A change applies at once and is kept for next
  time.
- **Template check.** Also in **Plinth settings**: each pair of colours of the template on screen
  whose contrast is too low to read well, such as `dim · color.button.text.rest on
  color.button.background.rest · 1.1:1 (needs 4.5:1)`, or **No contrast problems**. It only
  warns: the template stays on screen as it is. Plinth settings and the import window always use
  Plinth's own colours, whatever the template's theme.
- **The panel's size.** A template has to fit the panel as it is: 900×300 as a window, or the
  size of the display in full screen, counted in the display's scaled pixels (2560×1440 at 150 %
  is 1706×960). The `Templates` menu checks each template against that size with keys of 64
  pixels, whatever your **Key size**, so only one that needs a larger panel even then is listed
  as `name (invalid)`. A display on which the template on screen does not fit is refused, with
  the reason, and the panel stays where it was.

With the game in *Windowed (Fullscreen)* the taskbar is hidden, so picking a template from the
tray means leaving the game for a moment. The panel itself never takes focus.

The panel stays above normal windows, also one placed over its display. Another window that stays
on top too can cover it if it opens later, such as a search box some app opens when a button sends
it `Ctrl+F`. Plinth does not raise itself over that window, since it would hide what the button
just opened: move or close it, and the panel is there again.

### Using a touch screen on Windows

Plinth is meant for a small touch screen next to the main one, such as a bar display. To set
one up:

1. **Plug the screen's USB cable into the PC,** not into a phone charger. The touch input travels
   over that cable: on a charger the screen lights up but does not respond to touch.
2. **Tell Windows which display the touch belongs to.** An external touch screen starts out
   mapped to the main display, so a touch on it moves the pointer there. Open **Tablet PC
   Settings** (search for it in the Start menu), then **Setup… → Touch input**, and touch the
   screen it names; or run `MultiDigiMon -touch`, which does the same. Do it with Plinth
   closed: in full screen the panel covers the screen Windows asks you to touch.
3. **Open Plinth on that display:** click it in **Plinth settings** and choose **Full screen** in
   **Show as**.
4. **Turn off Windows' three- and four-finger gestures** in *Settings → Bluetooth & devices →
   Touch*. With them on, three fingers on the panel minimise every window, the game included,
   and the touch never reaches Plinth.

Then, with a finger:

- **A tap sends its keys when you lift the finger,** once, however long you held it. A long
  press does the same as a tap, never something else. Lifting the finger outside the button,
  or swiping, sends nothing.
- **Several fingers on several buttons press each of them;** several fingers on the same button
  press it once. Touching and holding never opens a menu.
- **The mouse pointer goes back to where it was.** A touch moves the Windows pointer to the
  point touched; after each tap, and before its keys go out, Plinth puts it back where it was
  outside the panel, so the game does not see it on the panel (a `[@cursor]` macro aims where
  your mouse was).
- **The mouse stays off the panel.** With the panel full screen on the touch screen, the mouse
  stops at its edge, so it does not wander onto the panel on its way down. It is on by default;
  turn off **Keep the mouse off the panel** in **Plinth settings**, or touch **Mouse** in the
  sidebar, to let it in.
- **Animations are on by default.** Pages slide and folders zoom even with Windows' **Animation
  effects** off (*Settings › Accessibility › Visual effects*); to follow that setting, or to fade
  instead, pick **Follow Windows** or **Reduce motion** under **Animations** in **Plinth
  settings**.

## Templates

Templates are YAML files, read from two folders:

- **Built-in**: the templates that come with Plinth, in the `templates` folder next to the
  program. Every new version of Plinth replaces them, so do not edit them there. On a Windows
  whose interface is in Spanish, `desktop/`, `features` and `v-rising/` show every label, the
  names of their folders and those of the pages of `features` and `v-rising/` in Spanish; their
  keys are the same in both languages (see
  [`languages`](docs/templates.md#languages) to do the same in yours).
  - **`desktop/`** is for everyday use, each key with an icon from
    [Lucide](https://lucide.dev), named in the template (`icon: "lucide:globe"`; see
    [Icons Plinth brings](docs/templates.md#icons-plinth-brings)). It opens on one page, `home`: the time, the CPU load and the
    memory in use, the CPU turning red above 80 % and the memory above 85 % (see
    [`show`](docs/templates.md#show)), `Volume down`, `Volume up`, and a key for each of five
    folders, which stay open after a key until `Back`, first in the sidebar, leaves them. `Apps`
    opens applications: `Browser`, `Explorer`, `Calculator`, `1Password`, `Gemini`, `Slack`,
    `Telegram`, `WhatsApp`, `Discord` and `Spotify`; `Games` opens `Steam`, `Battle.net` and
    `Razer`. Each of these keys only names a launcher: without a `launchers.json` of yours,
    Plinth opens them with its own list, and a key whose application is not installed is not
    shown, nor a folder left without keys (see [Launchers](docs/templates.md#launchers)).
    `Browser` drives the browser, with the shortcuts of Microsoft Edge: `New tab`, `Close tab`,
    `Reopen tab`, `Previous tab`, `Next tab`, `Reload`, `Full screen`, `Address bar`, `History`
    and `Downloads`; `Full screen` sends F11 on every tap and reads `Exit full screen` after one,
    until the next; it only counts its own taps, so full screen changed with the keyboard leaves
    it saying the opposite until it changes once more that way or the template is loaded again.
    `Windows` ("Escritorio" in Spanish) edits: `Copy`, `Cut`, `Paste`, `Undo`, `Redo`,
    `Select all`, `Find`, `Task Manager`, `Show desktop` (Win+D) and `Screenshot`
    (Win+Shift+S). `Media` ("Multimedia" in Spanish) sends the media keys: `Previous`,
    `Play/Pause`, `Next`, `Stop` and `Mute`; they and the volume keys act on what Windows plays,
    not on the game. It fits the 900×300 window with every key size.
  - **`features`** shows every function of the format, one page each, to try them with Notepad
    in front, where every key it sends goes: `Keys` (a key, a chord, a word typed as a list, the
    left arrow twice and Win+E), `Steps` (a word typed slowly, a key held 800 ms), `Hold and
    repeat` (Shift held until the next tap, a `.` every half second until the next tap, and
    Backspace while the key is held), `Gestures` (`a` on a tap, `b` on a long press, `c` on a
    double tap), `Readings` (the time with seconds, the date, the CPU load, red above 80, the
    memory in GB, and Caps Lock, which reads `Caps on` after a tap), `Folders` (one that closes
    after a key and one that stays open until `Back`), `Launchers` (the calculator and the
    file explorer) and `Icons` (the time, the CPU load and the memory with icons Plinth brings,
    one of Lucide and two of game-icons.net, the memory's in blue like its text). Each new function of the format gets a page here, not in `desktop/` (see
    [The built-in templates](docs/templates.md#the-built-in-templates)).
  - **`v-rising/`** puts V Rising's out-of-combat shortcuts on the panel, with the default keys
    of V Rising 1.1, and an icon from [game-icons.net](https://game-icons.net) on every game key.
    `Menus` opens the character, map, build, spellbook, V Blood and clan windows, the chat and
    the console, and `Close`, and has `Blood heal` and `Autorun`, which holds `W` until it is
    tapped again or `W` is pressed on the keyboard; `Emotes` sends `Alt+1` to `Alt+8`. From
    `Menus`, `Powers` opens a folder with the slots of the vampire powers wheel as `Shift+1` to
    `Shift+=` send them: the forms on top (wolf, bear, rat) and the other powers below
    (domination, blood heal, offer vein); it goes back home after a power. V Rising gives a key
    only to slots 1 to 8 of the wheel (`Shift+1` to `Shift+8`); the rat is slot 12, which has
    none by default, so `Rat` sends `Shift+=` and does nothing until that key is bound to the
    twelfth shapeshift in the game's controls. `Inventory` (take
    all, transfer all, sort, drop) and `Build tools` (rotate, repair, dismantle, exit) open
    folders that stay open after a key; `Back` and `Home` in the sidebar leave them. `Chat` and `Console` do nothing while the
    panel is locked. It fits the 900×300 window with every key size.
  - **`wow-default-keys`** uses World of Warcraft's default keys: the action bar keys `1` to
    `6`, the world map, character, bags, spellbook, quest log and talents, the action bar page
    switches `Shift+2` and `Shift+1`, and one button that opens the character window and the
    bags at once.
  - **`wow-demo`** opens the same game windows through Plinth's named World of Warcraft actions,
    and shows folders: `Raid` on its first page opens one with the group finder and the social
    window, which closes after a key, and inside it `Targets`, two pages that target you and
    your party with `F1` to `F4` and go back home after a key. `Back` and `Home` in the sidebar
    leave them.
- **My templates**: yours, in **`%APPDATA%\plinth\templates`**. The tray's **Open templates
  folder** opens it, and creates it if it does not exist yet. Plinth writes to it only when you
  import a Stream Deck profile and pick it as the place for the template, and never over a
  folder that is there, so your edits are safe.

Plinth opens with the template you chose last, or with the built-in `desktop/` the first time.
The World of Warcraft ones stay in **Built-in**, one pick away in the `Templates` menu. Earlier
versions copied the two World of Warcraft templates into your folder; those copies stay there, under
**My templates**, and a choice saved by an earlier version still opens your copy.

To bring a Stream Deck profile over, pick **Import Stream Deck profile…** in the tray's
`Templates` menu and choose the `.streamDeckProfile` file the Stream Deck app exported. Plinth
shows the template it makes and every key it left out or changed, with why, before it writes
anything; **Import** asks where to put it. Pages, folders, keyboard shortcuts, multi actions of
shortcuts and waits, buttons of two states, key images and title colours are imported. A key that
opens a website or a program becomes a launcher, which the window lists with exactly what it
opens, unticked: **Import** adds them to your `launchers.json`, and shows only the ones you tick.
Plugins and other actions are left out, and `import-report.json`, next to the template, keeps
them whole. A profile with nothing Plinth can import, such as one made only of plugins, makes no
template: the window lists what was left out, with why, and **Save report…** saves its
`import-report.json` wherever you pick.
See [Importing a Stream Deck profile](docs/templates.md#importing-a-stream-deck-profile).

**With an AI assistant.** Plinth has a guide that lets an AI assistant make a template with you,
without writing any YAML yourself: you tell it the game and the keys you use, it asks what it
needs, proposes the layout, and writes the file with the steps to save it. Download it from the
latest release in one of two forms:
[`plinth-templates.zip`](https://github.com/thenullstackdeveloper/plinth/releases/latest/download/plinth-templates.zip),
to install as a skill in an assistant that supports them, such as Gemini or Claude; or
[`plinth-templates.md`](https://github.com/thenullstackdeveloper/plinth/releases/latest/download/plinth-templates.md),
a single file to attach to a chat with any assistant. Its text is
[`docs/assistant/plinth-templates/SKILL.md`](docs/assistant/plinth-templates/SKILL.md).

To write your own, copy a built-in template into your folder, give it a new name ending in
`.yaml`, edit it in any text editor and pick **Reload templates** in the tray so it is listed. A
small one:

```yaml
schema_version: "1"
metadata:
  game: "World of Warcraft"
  version: "1"
  author: "you"
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
      - { id: bar_2, position: { row: 0, col: 1 }, keys: "shift+2", label: "Bar 2" }
      - { id: char_bags, position: { row: 1, col: 0 }, keys: ["c", "b"], label: "Char + bags" }
  - id: more
    components:
      - { id: talents, position: { row: 0, col: 0 }, action: "wow.talents", label: "Talents" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: mouse, position: { row: 1, col: 0 }, action: "app.toggle_mouse_guard", label: "Mouse" }
    - { id: quit, position: { row: 2, col: 0 }, action: "app.quit", label: "Quit" }
```

- **A page** has an `id` of its own (lower-case letters, digits and `_`, starting with a letter)
  and its `components`. A page or a folder may also have a `name` for people, up to 24
  characters on one line.
- **A button** has an `id`, a grid `position` and either `keys` or `action`, plus an optional
  `label`.
- **`keys`** is one key (`"m"`), a chord with `shift`, `ctrl`, `alt` or `win` (`"shift+1"`,
  `"win+d"`), or a list of up to 16 of them, sent in order. Keys are letters, digits, `f1` to
  `f24`, `space`, `enter`, `esc`, `tab`, `backspace`, the punctuation keys of the main block, the
  arrows (`up`, `down`, `left`, `right`), `home`, `end`, `pageup`, `pagedown`, `insert` and
  `delete`, the numpad (`num0` to `num9`, `nummultiply`, `numminus`, `numplus`, `numdivide`,
  `numdecimal`, `numenter`), `rshift`, `rctrl` and `ralt` (keys of their own, not modifiers),
  `capslock`, `numlock`, `scrolllock`, `printscreen`, `menu` and the media keys (`mute`,
  `volumedown`, `volumeup`, `playpause`, `nexttrack`, `prevtrack`, `stop`). A chord holds its
  modifiers 40 ms before and after the key, so games that read the keyboard once per frame see
  them: it takes 120 ms.
- **`action`** is one of the panel's own actions (`app.next_page`, `app.prev_page`,
  `app.go_to_page:<id>` for the page with that `id`, `app.toggle_lock`, `app.switch_sidebar`,
  `app.toggle_mouse_guard`, which keeps the mouse off the full-screen panel or lets it in,
  `app.quit`)
  or a named World of Warcraft action (`wow.world_map`, `wow.character`, `wow.bags`,
  `wow.spellbook`, `wow.quest_log`, `wow.talents`), sent with the game's default keys.
- **It has to fit.** A page is checked as a grid of square keys of 64 pixels, or more if its
  theme asks for it, whatever the `Key size`; a full-screen panel holds more than the 900×300
  window. With **Fill screen** the page's buttons then stretch to fill the page; with **Fixed
  keys** they are square keys of your `Key size`, or of the largest smaller one that fits. The
  sidebar holds up to 5 buttons. A template that does not fit the panel is rejected, not cut.
- **Colours and sizes** can be changed with an optional `theme` block: see
  [Theming a template](docs/theming.md).

A template can also be a folder with a `template.yaml` inside; only then can it bring its own PNG
or WebP images, for pictures and icons on the buttons and page backgrounds. Any template can
give a button its own colours, make a button cover several cells and pick its animations. Every
field, its limits and the format version are explained in
[The template format](docs/templates.md), and checked against the
[template schema](schema/plinth.template.schema.json).

A template that breaks a rule shows as `(invalid)` in the tray; pick it and the panel shows why,
while it keeps working with the template it had. Choosing a template re-reads its file; after
fixing an invalid one, pick **Reload templates** so the tray checks it again.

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
