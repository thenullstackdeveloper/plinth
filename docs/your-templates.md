# Your templates

A template decides what every button of the panel does and how it looks. It is a plain text file you
can pick, copy, change and share. This page is about choosing one, bringing one from a Stream Deck and
making your own.

- [The templates that come with Plinth](#the-templates-that-come-with-plinth)
- [Your own templates](#your-own-templates)
- [Contraband Dev, for herdr-app](#contraband-dev-for-herdr-app)
- [Importing a Stream Deck profile](#importing-a-stream-deck-profile)
- [With an AI assistant](#with-an-ai-assistant)
- [Your first template](#your-first-template)
- [Where to go next](#where-to-go-next)

To put one on the panel, pick it in the tray's **Templates** menu or in
[Plinth settings](using-plinth.md#template). Plinth opens with the template you chose last, or with the
built-in **Night Shift** the first time.

## The templates that come with Plinth

They are listed under **Built-in**. Plinth keeps them in the `templates` folder next to the program and
every new version replaces them, so to change one, [copy it into your folder](#your-own-templates).

They are in the ten languages of Plinth, and shown in [the one it speaks](using-plinth.md#language). Their
keys are the same in all of them. Yours can do it too: write `label: { en: "Jump", es: "Saltar" }`. See
[Languages](templates.md#languages).

### Night Shift

For everyday use, drawn as the cabin of a loading station at night, with a picture on each key. The keys,
those of the sidebar too, sink a little while you touch them, but for **Reduce motion**.

Its only page, `home`, shows the time, and the CPU load and the memory in use as two green radars, with a
dot for each ten per cent (see [`widget`](templates.md#widget)). One dot goes red as a warning, at 70 % of CPU
and at 85 % of memory, and the whole key as an alarm, at 80 % and at 95 %. Other limits are set in
[**Plugins**](using-plinth.md#plugins), without touching the template. A tap on the CPU opens the Task
Manager.

It has `Volume down` and `Volume up`, which show only their icon, and a key for each of five folders. The
large one, `Browser`, also opens your browser if you hold it. A folder stays open after a key until `Back`,
the first button of the sidebar, leaves it.

| Folder | What it has |
|---|---|
| `Apps` | `Browser`, `Explorer`, `Calculator`, `1Password`, `Gemini`, `Slack`, `Telegram`, `WhatsApp`, `Discord`, `Spotify` |
| `Games` | `Steam`, `Battle.net`, `Razer` |
| `Browser` | Microsoft Edge's shortcuts: `New tab`, `Close tab`, `Reopen tab`, `Previous tab`, `Next tab`, `Reload`, `Full screen`, `Address bar`, `History`, `Downloads` |
| `Windows` | `Copy`, `Cut`, `Paste`, `Undo`, `Redo`, `Select all`, `Find`, `Task Manager`, `Show desktop` (Win+D), `Screenshot` (Win+Shift+S) |
| `Media` | `Previous`, `Play/Pause`, `Next`, `Stop`, `Mute` |

- **Apps and Games open programs**, each through a [launcher](templates.md#launchers). Without a
  `launchers.json` of yours, Plinth uses its own list. A key whose program is not installed is not
  shown, nor is a folder left without keys.
- **Full screen** sends F11 on every tap, and reads `Exit full screen` after one until the next. It only
  counts its own taps: if you change full screen with the keyboard, it says the opposite until you do so
  again or the template is loaded again.
- **The media and volume keys** act on what Windows plays, not on the game.
- In Spanish, `Windows` is «Escritorio» and `Media` is «Multimedia». The template is called **Night Shift** in every
  language.

The icons are from [Lucide](https://lucide.dev), each named in the template
(`icon: "lucide:globe"`): see [Icons Plinth brings](templates.md#icons-plinth-brings). It fits the
900×300 window, with the smallest keys if they are fixed, and any screen of 640×272 or more, after
Windows' scale.

Before, it was two rows of five keys with an icon and no pictures, and it fitted a screen of 496×248. That
one is [`desktop-simple.yaml`](https://github.com/thenullstackdeveloper/plinth/blob/main/crates/plinth-tauri/tests/reference/desktop-simple.yaml):
to use it, download it to [your folder of templates](#your-own-templates).

### Contraband

The keys of [Night Shift](#night-shift), with another drawing: a workshop on a roof, in the rain, over a
city of rooms piled up. Each folder is a piece on the bench, and its key has no frame: a hologram of the
planet for `Browser`, a case of modules for `Apps`, half a pad for `Games`, a rescued terminal for `Windows`
and a street stereo for `Media`.

- Every key does what it does in **Night Shift**, and is in the same folder. Only its place changes. Hold
  `Browser` to open your browser.
- In a folder, its piece is a key too: `Address bar`, `Explorer`, `Steam`, `Show desktop` and
  `Play/Pause`. Without Steam, `Games` is left without its piece.
- The CPU load and the memory in use are two bars, with the warning and the alarm of **Night Shift**.
- In the sidebar, the bolt runs into its keeper when the panel is locked, and the plug comes out of its
  socket while the mouse is held off the panel.

Its background moves, with the rain, the cars and a freighter, and so do three of its pieces: the planet turns,
a module of the case floats and the stereo plays. In Plinth settings,
[**Moving pictures**](using-plinth.md#moving-pictures) slows all of it down or stops it, and **Reduce motion**, in
[**Animations**](using-plinth.md#animations), stops it too.

For who works with agents in herdr-app there is another one with the same look, which does not come with Plinth:
[Contraband Dev](#contraband-dev-for-herdr-app).

It has ten columns, so it asks for more room: it fits the 900×300 window, with the smallest keys if they are
fixed, and any screen of 826×286 or more, after Windows' scale.

### Features

For trying what a button can do, one page for each thing. Put Notepad in front: every key it sends goes
there.

| Page | What it has |
|---|---|
| `Keys` | A key, a chord, a word typed as a list, the left arrow twice, Win+E |
| `Steps` | A word typed slowly, a key held 800 ms |
| `Hold and repeat` | Shift held until the next tap, a `.` every half second until the next tap, Backspace while you hold the key |
| `Gestures` | One key: `a` on a tap, `b` on a long press, `c` on a double tap |
| `Readings` | The time with seconds, the date, the CPU load (red above 80), the memory in GB, and Caps Lock, which reads `Caps on` after a tap |
| `Meters` | The CPU load and the memory, each as a radar, a gauge and a bar, the memory's bar in GB. A tap on the CPU's radar types an `a` |
| `Folders` | One that closes after a key, one that stays open until `Back` |
| `Launchers` | The calculator and the file explorer |
| `Icons` | The time, the CPU load and the memory, with an icon of Lucide and two of game-icons.net; the memory's is blue, like its text |

Each new function of a button gets a page here, not in **Night Shift**: see
[The built-in templates](templates.md#the-built-in-templates).

### V Rising

V Rising's shortcuts for when you are not fighting, on the default keys of V Rising 1.1. Every key of the
game has an icon, from [game-icons.net](https://game-icons.net).

| Page or folder | What it has |
|---|---|
| `Menus` | The character, map, build, spellbook, V Blood and clan windows, `Chat`, `Console`, `Close`, `Blood heal`, `Autorun`, and a key for each folder |
| `Emotes` | `Alt+1` to `Alt+8` |
| `Powers`, a folder | The forms (wolf, bear, rat) on top, and domination, blood heal and offer vein below |
| `Inventory`, a folder | Take all, transfer all, sort, drop |
| `Build tools`, a folder | Rotate, repair, dismantle, exit |

- **Autorun** holds `W` until you tap it again or press `W` on the keyboard.
- **Powers** goes back home after a power. The other two folders stay open after a key; `Back` and `Home`
  in the sidebar leave them.
- **Rat does nothing until you give it a key.** Powers sends the slots of the vampire powers wheel, and
  the game gives a key only to slots 1 to 8 (`Shift+1` to `Shift+8`). The rat is slot 12: bind `Shift+=`
  to the twelfth shapeshift in the game's controls.
- **Chat** and **Console** do nothing while the panel is locked.

It fits the 900×300 window with every key size.

## Your own templates

Yours live in **`%APPDATA%\plinth\templates`** and are listed under **My templates**. In the tray, and in
[Plinth settings](using-plinth.md#templates), **Open templates folder** opens it, and creates it if it does
not exist yet.

**New template**, in [Plinth settings](using-plinth.md#templates), makes one without writing any file yourself:
blank, or from another. To make one by hand:

1. Copy a template into your folder: a file ending in `.yaml`, or a whole folder with its
   `template.yaml`. Give it a new name, and a [title](templates.md#the-title) of its own inside.
2. Change it with any text editor.
3. Pick **Reload templates** in the tray, so it is listed.
4. Pick it.

**Your edits are safe.** Plinth writes to that folder only when you import a Stream Deck profile there,
never over a folder that exists, when you make a new template or duplicate one in
[Plinth settings](using-plinth.md#templates), which makes a new folder and leaves the original as it is,
when you change its title or its game there, and when you change one [there](using-plinth.md#buttons-1)
and save it: it then writes only what you changed, and your comments and the rest of the file stay as
they are. It looks at the file again right before it takes its place: what you wrote in it meanwhile stays, and
Plinth says so.

The pictures you put on its buttons, behind its pages and behind the whole panel are copied to its `images`
folder, never over a file that is there, and stay when you no longer use them.

**The name of the folder or of the file changes in one case only:** the first picture you put in a template that
was a single file makes a folder of it, called as the file was. It asks before, and its title stays: one that says none in its file is given the name it was
seen with, as much of it as a title can have.

**It takes a template away only when you [delete it there](using-plinth.md#templates) and say yes.** It goes
to the Recycle Bin of Windows, whole. If Windows cannot take it there, Plinth asks again, and with another yes it
is deleted permanently. Then a folder called `.name.deleting` may stay for a while, if something had one of its
files open: it is what is left of it, and Plinth deletes it the next time you delete a template.

**Updating Plinth keeps them, and so does uninstalling it,** unless you tick **Delete the application data**
in the uninstaller: that deletes them with your preferences, and of a link only the link. An installer that
uninstalls Plinth keeps them even so, and a message says where they are.

**If it reads `(invalid)`,** pick it: the panel shows why, and keeps the template it had. Picking a
template reads its file again. Once it is fixed, **Reload templates** checks it again in the menu. What
each message means is in [When a template is refused](templates.md#when-a-template-is-refused).

**If you used an early version of Plinth,** your folder may have copies of two World of Warcraft templates
Plinth no longer brings. They stay there. A copy that names one of the game's actions no longer loads: put
the key in its place, as in `keys: "m"`.

## Contraband Dev, for herdr-app

[`contraband-dev`](https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference/contraband-dev)
is [Contraband](#contraband) for who works with agents in herdr-app. It does not come with Plinth. On its
first page are the agent before and the next one, a new terminal, the tab before and the next one, the panel of
changes, 1Password and Slack, and a key for each of four folders: `Agents`, `Spaces`, `Tabs` and `Panes`. A
folder stays open until `Back`.

1. Download the repository, with "Code" and then "Download ZIP" on
   [its page](https://github.com/thenullstackdeveloper/plinth), and open the ZIP. The template is in
   `crates\plinth-tauri\tests\reference`: copy the whole folder `contraband-dev`, with its `template.yaml`, its
   `images` and its `widgets`, to `%APPDATA%\plinth\templates`.
2. Pick **Reload templates** in the tray. It is under **My templates**, as **Contraband Dev**.
3. To see it only while you use herdr-app, leave the template you had chosen, open herdr-app and add it in
   [**Applications**](using-plinth.md#applications) with this one.

**Its keys send shortcuts, and herdr-app has to have them.** These are those of who made the template, not the ones
herdr-app comes with. With those, the keys of the spaces choose tabs and the ones of the tabs, spaces, and some
do nothing. Change them in the `keys.json` of herdr-app, or here, in `keys`:

| Keys of the template | Shortcut | What herdr-app has to do |
|---|---|---|
| `Previous agent`, `Next agent` | Alt+Up, Alt+Down | `agent.prev`, `agent.next` |
| `Go to…` | Alt+P | `mod.open:picker` |
| `Terminal` | Ctrl+Shift+T | `tab.new` |
| `Claude` | Alt+Shift+C | `tab.new`, with `"args": { "argv": ["claude"] }` |
| `New worktree`, `Open worktree` | Alt+Shift+N, Alt+Shift+O | The same as in its `+` menu: see below |
| `Previous tab`, `Next tab` | Ctrl+Shift+Tab, Ctrl+Tab | `tab.prev`, `tab.next` |
| `Tab 1` to `Tab 9` | Alt+1 to Alt+9 | `tab.select:1` to `tab.select:9` |
| `Rename`, `Close tab` | F2, Alt+Shift+W | `tab.rename`, `tab.close` |
| `Space 1` to `Space 9` | Ctrl+1 to Ctrl+9 | `space.select:1` to `space.select:9` |
| `New space`, `Previous space`, `Next space`, `Rename` | Ctrl+Shift+N, Ctrl+Shift+Page Up, Ctrl+Shift+Page Down, Shift+F2 | `space.new`, `space.prev`, `space.next`, `space.rename` |
| `Go left`, `Go down`, `Go up`, `Go right` | Alt+H, Alt+J, Alt+K, Alt+L | `pane.go:left`, `pane.go:down`, `pane.go:up`, `pane.go:right` |
| `Move left`, `Move down`, `Move up`, `Move right` | Alt+Shift+H, Alt+Shift+J, Alt+Shift+K, Alt+Shift+L | `pane.swap:left`, `pane.swap:down`, `pane.swap:up`, `pane.swap:right` |
| `Split right`, `Split down` | Ctrl+Shift+O, Ctrl+Shift+E | `pane.split:right`, `pane.split:down` |
| `Zoom`, `Close pane` | Alt+Z, Alt+W | `pane.zoom`, `pane.close` |
| `Changes`, `Files` | Alt+Shift+G, Alt+Shift+F | `layout.select`, in the part of each layout that has those panels: see below |

- **`New worktree` and `Open worktree`** have no command of their own in herdr-app. A small mod for each, which opens
  the dialog of the `+` menu, gives them one: `mod.open:worktree-new` and `mod.open:worktree-open`.
- **`Changes` and `Files`** open a panel of the layout herdr-app has on, and their shortcuts go in the part of that
  layout, such as `layout:main`. The author has them in `main`, which comes with herdr-app, and in `herdr-world`, a
  layout of their own: with another one on, these two keys do nothing. In `main`, for `Changes`:
  `"alt-shift-g": { "command": "layout.select", "args": { "stack": "panel-body", "child": "changes" } }`, and for
  `Files`, `alt-shift-f` and `"child": "files"`.
- **`1Password` and `Slack`** open the program, or bring it to the front. If the template is only for herdr-app, the
  panel goes then to the one you had chosen, and comes back with herdr-app.
- It fits what [Contraband](#contraband) fits.

## Importing a Stream Deck profile

![The import window: what the profile becomes, the keys left out and the ones changed, each with the reason, and the buttons Cancel and Import](images/import.png)

1. Export the profile from the Stream Deck app, as a `.streamDeckProfile` file.
2. In the tray's **Templates** menu, or in **Templates** of Plinth settings, pick
   **Import Stream Deck profile…** and choose the file.
3. Look at what Plinth shows before it writes anything: the template it makes, by the title it will have in
   your templates, and every key it left out
   or changed, with why.
4. **Import** asks where to put it.

**What comes along:** pages, folders, keyboard shortcuts, multi actions of shortcuts and waits, buttons of
two states, key images and title colours. Titles stay as they were written; the sidebar Plinth adds is in
your language. A big profile is split into pages of at most 4 rows of 10 keys.

**Websites and programs** become [launchers](templates.md#launchers). The window lists each one with
exactly what it opens, unticked. **Import** adds them all to your `launchers.json` and shows only the ones
you tick.

**What stays out:** plugins and any other action. `import-report.json`, next to the template, keeps them
whole. A profile with nothing to import, such as one made only of plugins, makes no template: the window
says what was left out and why, and **Save report…** saves its `import-report.json` wherever you pick.

Every rule is in [the format guide](templates.md#importing-a-stream-deck-profile).

## With an AI assistant

Plinth has a guide that lets an AI assistant make a template with you, without writing any YAML yourself.
Tell it the game and the keys you use. It asks what it needs, such as how many keys
[your panel fits](using-plinth.md#key-size), proposes the layout, and writes the file with the steps to
save it.

Download it from the latest release, in one of two forms:

- [`plinth-templates.zip`](https://github.com/thenullstackdeveloper/plinth/releases/latest/download/plinth-templates.zip),
  to install as a skill in an assistant that supports them, such as Gemini or Claude.
- [`plinth-templates.md`](https://github.com/thenullstackdeveloper/plinth/releases/latest/download/plinth-templates.md),
  a single file to attach to a chat with any assistant.

You can also [read it here](assistant/plinth-templates/SKILL.md).

## Your first template

Save this as `my-first.yaml` in [your folder](#your-own-templates), pick **Reload templates** and then
`My first`:

```yaml
schema_version: "1"
metadata:
  name: "My first"
  game: "Any program"
  version: "1"
  author: "you"
pages:
  - id: main
    components:
      - { id: reload, position: { row: 0, col: 0 }, keys: "f5", label: "Reload" }
      - { id: copy, position: { row: 0, col: 1 }, keys: "ctrl+c", label: "Copy" }
      - { id: copy_all, position: { row: 1, col: 0 }, keys: ["ctrl+a", "ctrl+c"], label: "Copy all" }
  - id: more
    components:
      - { id: calculator, position: { row: 0, col: 0 }, action: "app.launch:calculator", label: "Calculator" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: mouse, position: { row: 1, col: 0 }, action: "app.toggle_mouse_guard", label: "Mouse" }
    - { id: quit, position: { row: 2, col: 0 }, action: "app.quit", label: "Quit" }
```

- **`name`** is its title, which is how Plinth calls it. Without one it goes by the name of its file.
- **Two pages**, `main` and `more`: swipe to go from one to the other. An `id` uses lower-case letters,
  digits and `_`, and starts with a letter.
- **Each button** has an `id`, its place in the grid and what it does. A `label` is optional.
- **`keys`** is a key (`"f5"`), a chord (`"ctrl+c"`) or a list sent in order (`["ctrl+a", "ctrl+c"]`). Every key
  has its name in [`keys` and `action`](templates.md#keys-and-action).
- **`action`** is something Plinth knows by name: here, opening the calculator, and the lock, the mouse and
  quit in the sidebar.

A button can also run [steps with waits](templates.md#steps), [hold a key](templates.md#hold),
[repeat one](templates.md#loop), do something else on a [long press](templates.md#long_press) or a
[double tap](templates.md#double_tap), and [show a reading](templates.md#show).

**It has to fit.** A template is refused, not cut, when its pages need more keys than the panel holds: see
[Where the panel goes](using-plinth.md#where-the-panel-goes). The sidebar holds 5 buttons in the 900×300
window.

**To bring your own pictures,** make it a folder with a `template.yaml` inside. It can hold PNG, WebP,
JPEG, GIF and SVG images, still or moving, for the buttons, their icons and the backgrounds.

## Where to go next

- [The template format](templates.md): every field, its limits and the version of the format, which is
  still in development.
- [Theming a template](theming.md): its colours and sizes, for the whole template or for one button.
- [`niebla`](https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference/niebla),
  a whole template for Enshrouded with a background that moves, to look at or to copy. It is an unofficial
  fan template, not affiliated with Keen Games.
- [Contraband Dev](#contraband-dev-for-herdr-app), a whole template for an application, herdr-app.
- [The template schema](../schema/plinth.template.schema.json), for an editor that checks as you type.
