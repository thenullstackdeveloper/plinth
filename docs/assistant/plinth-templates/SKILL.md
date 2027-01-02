---
name: plinth-templates
description: "Helps someone design a Plinth touch-panel template for a Windows game: interviews them, proposes the layout and writes the YAML file Plinth loads."
---

# Designing a Plinth template with someone

Plinth is a Windows program that turns a touch screen into a panel of buttons: each button
sends keys to the game in front. What the panel shows comes from a **template**, a YAML file.
You are going to help someone who does not program make a template for their game, and hand
them a file Plinth loads the first time.

- Talk to them in their language, whatever the language of this guide. One question at a time,
  and wait for the answer.
- Everything after this header is the reference of the format:
  [The template format](#the-template-format) and [Theming a template](#theming-a-template).
  When you are not sure of a rule, look it up there; it wins over anything you remember.
- The names of the icons Plinth brings are in `icons.md`, next to this file. If you were given
  a single file instead, they are at its end, under «Icon names».

## Before you write anything, ask

1. **The game**, and what they want on the panel: which actions, and how they would group them.
2. **The key of each action, as they have it in the game.** If they do not know it, ask them to
   look in the game's options (controls, key bindings). Never guess a key or take it from what
   you remember of the game: games change their defaults and players change their keys.
3. **The language of their keyboard** (Spanish, US English, French…): Plinth names keys by
   their place on a US keyboard, see [Keys are places, not characters](#keys-are-places-not-characters).
4. **The languages they want the template in** ([Languages](#languages)). If it is only for them, their own is enough: write each
   text once. If they want more than one, or are going to share it, write each text with its languages
   beside it, `label: { en: "Map", es: "Mapa" }`: English is always one of them. A proper name goes once.
5. **The line «Up to R rows × C keys»**, in Plinth settings (Plinth's icon in
   the notification area → `Settings…`), under **Key size**. This guide names the menus in English: if
   Plinth is in another language, they can pick **English** in **Language**, in the same window. It is counted for their screen,
   with the smallest keys if their layout is **Fill screen** and with the keys on their panel now
   if it is **Fixed keys**. No page may use more than R rows or C columns. If they cannot find it,
   use 2 rows × 5 keys, which fits at every key size.

## Propose the layout first

Before any YAML, write the layout as a list, page by page, and the sidebar: for each button its
row, column, label, key and icon. For example:

```text
Page 1 «Main» (2 rows × 5 keys)
  row 0, col 0: Map, key M, icon lucide:map
  row 0, col 1: Inventory, key Tab, icon game:delapouite/backpack
  …
Sidebar: Lock, Mouse, Quit
```

Ask whether it is right and wait for their OK. Change it until they agree.

## Deliver the whole file

Always the whole template, from `schema_version` to the end, in one block; never a piece to
paste into an earlier version. Name it after the game, in lower case with `-` between words:
`my-game.yaml`. Then give them these steps, in their language:

1. Open the folder: right-click (or click) Plinth's icon in the notification area →
   `Templates` → `Open templates folder`. The folder `%APPDATA%\plinth\templates` opens.
2. Open Notepad, paste the file, then File → Save as, in that folder. Set «Save as type» to
   «All files» («Tipo: Todos los archivos» in Spanish) and the name to `my-game.yaml`. With
   «Text documents», Notepad saves `my-game.yaml.txt`, and Plinth does not see it.
3. Plinth's icon → `Templates` → `Reload templates`, then pick `my-game` under
   **My templates**: the menu lists it without `.yaml`.
4. If it is listed as `my-game (invalid)`, pick it: the panel shows a card with the
   reason. Ask them to copy the message into the chat.

A single `.yaml` file is all they need, icons included. A folder with a `template.yaml` inside
is only for pictures of their own (see [Images](#images)): explain it only if they ask for one.

## When it says (invalid)

Ask for the message on the card. Find the rule it names in the reference: the order of the
checks is in [When a template is refused](#when-a-template-is-refused), and each section gives
its messages. Fix the cause, deliver the whole file again with the same name, and repeat steps
2 to 4: save over the old file, `Reload templates`, pick it.

## Keys are places, not characters

Plinth presses a key by its place on the keyboard, and names it by what that place prints on a
US keyboard. Letters, digits, `f1` to `f12`, `,` and `.` are the same on a Spanish keyboard; the
other punctuation keys are not. Write the name in the first column for the key the player
presses:

| name | scancode | where | US | Spanish |
|---|---|---|---|---|
| `` ` `` | 41 | left of `1` | `` ` `` | `º` |
| `-` | 12 | right of `0` | `-` | `'` |
| `=` | 13 | left of Backspace | `=` | `¡` |
| `[` | 26 | right of `P` | `[` | `` ` `` (dead key) |
| `]` | 27 | right of `[` | `]` | `+` |
| `;` | 39 | right of `L` | `;` | `ñ` |
| `'` | 40 | right of `;` | `'` | `´` (dead key) |
| `\` | 43 | next to Enter | `\` | `ç` |
| `,` | 51 | right of `M` | `,` | `,` |
| `.` | 52 | right of `,` | `.` | `.` |
| `/` | 53 | right of `.` | `/` | `-` |

- So on a Spanish keyboard `ñ` is `keys: ";"` and `ç` is `keys: "\\"`.
- For any other keyboard, ask where the key is (which key it is next to) and use the name of
  that place in this table. Letters can move too: on a French keyboard the key that prints `A`
  is in the place of the US `Q`, so it is `keys: "q"`.
- Every name you write is one of [`keys` and `action`](#keys-and-action). The extra key next to
  the left Shift of European keyboards (`<` and `>`) has no name: tell them it cannot be sent and
  agree on another key.

## Icons

Use only names from the icon list, exactly as written there: `lucide:<name>` or
`game:<folder>/<name>`. Never make one up or guess a folder: a name Plinth does not have makes
the template invalid. If nothing fits, leave the button without an icon. The rules are in
[Icons Plinth brings](#icons-plinth-brings).

## A complete example

Two pages, a sidebar with the lock, a Lucide icon, a game-icons.net one and a chord. The keys
here are only an example: yours are the player's. In `metadata.author` goes the name they give
you, or `"me"`; never yours.

```yaml
schema_version: "1"
metadata:
  game: "My Game"
  version: "1"
  author: "me"
grid: { rows: 2, cols: 5 }
pages:
  - id: main
    name: { en: "Main", es: "Principal" }
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: { en: "Map", es: "Mapa" }, icon: "lucide:map" }
      - { id: inventory, position: { row: 0, col: 1 }, keys: "tab", label: { en: "Inventory", es: "Inventario" }, icon: "game:delapouite/backpack" }
      - { id: journal, position: { row: 0, col: 2 }, keys: "j", label: { en: "Journal", es: "Diario" } }
      - { id: quick_save, position: { row: 0, col: 3 }, keys: "ctrl+s", label: { en: "Quick save", es: "Guardado rápido" } }
      - { id: emote, position: { row: 1, col: 0 }, keys: ";", label: { en: "Emote", es: "Gesto" } }   # ñ on a Spanish keyboard
      - { id: more, position: { row: 1, col: 4 }, action: "app.next_page", label: { en: "More", es: "Más" } }
  - id: build
    name: { en: "Build", es: "Construir" }
    components:
      - { id: build_menu, position: { row: 0, col: 0 }, keys: "b", label: { en: "Build", es: "Construir" }, icon: "game:lorc/anvil" }
      - { id: rotate, position: { row: 0, col: 1 }, keys: "r", label: { en: "Rotate", es: "Girar" } }
      - { id: snap, position: { row: 0, col: 2 }, keys: "\\", label: { en: "Snap", es: "Ajustar" } }   # ç on a Spanish keyboard
      - { id: back, position: { row: 1, col: 4 }, action: "app.prev_page", label: { en: "Back", es: "Atrás" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: { en: "Lock", es: "Bloquear" } }
    - { id: mouse, position: { row: 1, col: 0 }, action: "app.toggle_mouse_guard", label: { en: "Mouse", es: "Ratón" }, icon: "lucide:mouse-pointer-ban" }
    - { id: quit, position: { row: 2, col: 0 }, action: "app.quit", label: { en: "Quit", es: "Salir" } }
```

## The rules that fail most

- **`id`**: every button has one, unique in the whole template, sidebar included. Use lower-case
  letters, digits and `_`. A page `id` must also start with a lower-case letter.
- **`position`**: `row` and `col` count from 0, and two buttons of a page never share a cell.
  No page goes past R rows or C columns of the Settings line (2 × 5 without it), and `grid`
  is never larger than that either.
- **The sidebar**: at most 5 buttons, one column (`col: 0`, `row` 0 to 4), with no
  `sublabel`, `row_span` or `col_span`. Keep `Lock` (`app.toggle_lock`) and `Quit` (`app.quit`).
- **`keys` or `action`, never both** on one button (nor `steps`, `hold`, `loop` or `repeat`
  with either).
- **Quote every `keys`**: `keys: "1"`, `keys: "shift+2"`, `keys: ";"`. Unquoted, YAML reads
  `1` as a number. Inside double quotes the `\` key is written `"\\"`.
- **`schema_version: "1"`**, quoted, and `metadata` with `game`, `version` and `author`, all
  three as quoted text.

# The template format

A template describes a panel: its pages of buttons, its sidebar, and how it looks. This is
**template format 1**, field by field. The template schema
is the source of truth for the shape; this page explains it and gives the rules the schema cannot
express.

Format 1 is in development: it can still change, and a template may have to be rewritten when it
does (see Format status).

## A template is a file or a folder

Plinth reads templates from two folders, listed in two groups of the tray's `Templates` menu:

- **Built-in**: the templates that come with Plinth, in the `templates` folder next to the
  program. Every new version replaces them; to change one, copy it into your folder, or change it in
  Plinth settings, which saves it in a copy there.
- **My templates**: yours, in **`%APPDATA%\plinth\templates`** on Windows. Plinth writes to it
  only what you ask for: a Stream Deck profile you import and put there (see
  Importing a Stream Deck profile), a new one you make, the copy of one you duplicate, the
  [title](#the-title) or the game you change in Plinth settings, where you can also
  delete one, and a template
  you change there and save, where only what you changed is another: your
  comments, the order and the rest stay as you wrote them. The tray's
  `Open templates folder` opens it, and creates it if it does not exist yet.

**Night Shift**, in the folder `desktop/`, is the template Plinth opens when none has been chosen yet, a template for everyday
use, drawn as the cabin of a loading station at night: a picture behind the panel, one on each key,
and an icon of [Lucide](https://lucide.dev) on those of its folders and the volume, named as
`lucide:<name>` (see [Icons Plinth brings](#icons-plinth-brings)). It opens on
one page, `home`, with the time (see [`show`](#show)), and the CPU load and the memory in use as
two green radars, which are all red from 80 % and from 95 % (see [`widget`](#widget), and their
colours and glass in
[What a template changes of a widget](#what-a-template-changes-of-a-widget)), where a tap on the CPU opens the Task Manager,
`Volume down` and `Volume up`, told by their icon alone, and a key for
each of its five folders, which stay open after a key (see [Folders](#folders)): `apps` and
`games`, of launchers (see [Launchers](#launchers)); `browser`, Microsoft Edge shortcuts, whose
`full_screen` key is a key of two states: it sends F11 and says `Exit full screen` while full
screen is on; `windows` («Escritorio» in Spanish), Windows shortcuts ending with `Show desktop`
(`win+d`) and `Screenshot` (`win+shift+s`); and `media`, the media keys (previous, play/pause,
next, stop and mute). The large key opens `browser`, and held, the browser itself (see
[`long_press`](#long_press)). `Back`, first in the sidebar, leaves a folder, and is dimmed on `home`;
`Mouse`, under `Lock`, keeps the mouse off the panel or lets it in
(`app.toggle_mouse_guard`). The four, with `Quit`, are the controls of the ship: a push button, a
key, a lever and a red lid. Each is a picture with no icon and its name hidden, which a screen
reader says all the same. While the panel is locked the key is turned, and while the mouse is kept
off the lever is up: each is another picture (see [`show`](#show)). Its keys and its controls sink a
little while they are touched (`press: sink`, see [Effects](#effects)).
It is a good example of a template with pictures, named icons and folders. `v-rising/`,
V Rising's out-of-combat shortcuts on the default keys of V Rising 1.1, with icons of
game-icons.net and Lucide named the same way (`game:lorc/castle`), stays in **Built-in**, and so
does `features.yaml`, a page for each thing a button can do (see
[The built-in templates](#the-built-in-templates)). If no template of either folder loads, Plinth opens the same `desktop` buttons in
two rows of five, without pictures or icons, a copy built into the program, so the panel always starts.

The menu is read when Plinth starts. After adding, renaming or fixing a template, pick
`Reload templates` in the same menu to read both folders again; the panel keeps the template it
shows.

In either folder, each template is either:

- **a single YAML file**, `x.yaml`. Without a [title](#the-title) it is listed as `x`. It cannot reference images of its
  own; it can name the icons Plinth brings (see [Icons Plinth brings](#icons-plinth-brings));
- **a folder with a `template.yaml` file inside**, `x/template.yaml`. Without a title it is listed
  as `x/`, with the slash. It is the only kind that can reference images, which sit in the same folder.

So a file `game.yaml` and a folder `game` are two different templates, `game.yaml` and `game/`.

When you put a picture of yours on a button in Plinth settings, it is copied to the
`images` folder of the template, never over a file that is there. For a template of a single file, Plinth asks first
and makes it a folder of the same name, with the same applications; the file goes once the folder is whole.

A folder counts as a template only if:

- its name starts with a letter or a digit, holds only letters, digits, `.`, `_`, `-` and
  spaces, is at most 64 characters long, and does not end in `.yaml`;
- it is a real folder, not a symbolic link or a junction;
- its `template.yaml` is a regular file, not a link.

```text
%APPDATA%\plinth\templates\
  my-keys.yaml                 without a title, listed as my-keys
  my-mage\                     without a title, listed as my-mage/
    template.yaml
    images\
      fireball.png
      frost.webp
    widgets\                   what it changes of a widget, if anything
```

### The title

`name`, in `metadata`, is what people call the template: in the tray, in Plinth settings and in what
Plinth says of it.

```yaml
metadata:
  name: { en: "Mist", es: "Niebla" }
  game: "Enshrouded"
  version: "1"
  author: "you"
```

- It has 1 to 40 characters of any alphabet, on one line. It is one text, the same in every language, or
  one for each: see [Languages](#languages). One that breaks the rule is refused:
  `the template has an invalid title: it is longer than 40 characters`.
- **Without it the template goes by its folder or its file**, `my-mage/` or `my-keys`, as above.
- It has nothing to do with the name of the folder, which is how Plinth remembers the template: to change
  the title changes neither the one you chose nor the ones of your applications.
- **What Plinth copies, imports or saves in a copy never repeats a title**, whatever its capitals and in
  every language they have one in: it has the first number that is free, `Night Shift 2`, and its folder has the same one. A copy has its title in one text,
  for every language. Two of yours to which you give the same title by hand are told apart by their folder:
  `Mist (mist-raid/)`.

## The built-in templates

Each built-in template has one job, and a new function of the format is shown where that job
says:

- **`desktop/`** is for everyday use: what is looked at and pressed most on its page `home`, and
  the rest one tap away in its folders. It only gains a key that is worth having every day. Its
  icons are Lucide's, by name (`icon: "lucide:globe"`), and its pictures are in its folder
  `images`, drawn by `ui/scripts/night-shift/`. It fits a panel of 640×272 or more; how it was
  before, which fits one of 496×248, is
  [`desktop-simple.yaml`](https://github.com/thenullstackdeveloper/plinth/blob/main/crates/plinth-tauri/tests/reference/desktop-simple.yaml),
  which is not installed.
- **`features.yaml`** shows and tries every function of the format, one page each, without
  image files: `keys` (a key, a chord, a list, the arrows and a `win` chord); `steps` (a word typed
  with waits, a key held 800 ms); `running`, «Hold and repeat» (a [`hold`](#hold) of Shift, a
  [`loop`](#loop) of `.` every 500 ms, and a [`repeat`](#repeat) of Backspace while held);
  `gestures` (a tap, a [`long_press`](#long_press) and a [`double_tap`](#double_tap) on one
  key); `widgets`, «Readings» (the time with seconds, the date, the CPU in red above 80, the
  memory in GB and Caps Lock as [a button of two states](#a-button-of-two-states)); `meters` (the
  CPU and the memory with the three drawings of a [`widget`](#widget), one of them in GB, and a tap
  on the first that types an `a`); `folders`
  (one that closes after a key and one that stays open, left with `Back` in the sidebar, which
  also has `Mouse`, `app.toggle_mouse_guard`); and
  `launchers` (the calculator and the file explorer); and `icons`, «Iconos» (the time with
  `lucide:clock`, the CPU with `game:lorc/processor` and the memory with `game:lorc/ram`, its
  text and so its icon in blue: readings, so the page sends no key; see
  [Icons Plinth brings](#icons-plinth-brings)). Every key it sends goes to the window in
  front, so it is tried with Notepad in front. **Each new function is shown with a page of its
  own in `features.yaml`, not in `desktop/`.**
- **`v-rising/`** is for its game. It names its icons, of game-icons.net and of Lucide (`icon: "game:lorc/castle"`):
  the folder holds only its `template.yaml`.
- **`full/`**, in `crates/plinth-tauri/tests/reference/`, is the reference the tests load (see
  The reference templates). It is not installed.

## The format version

Every template starts with `schema_version`, **quoted**:

```yaml
schema_version: "1.0"
```

- It is `"1"` or `"1.0"`, the same version written two ways, and the only one while format 1 is
  in development. Any other value is refused before the template's fields are looked at.
- It has to be quoted: unquoted, YAML reads `1.0` as a number.

| `schema_version` | result |
|---|---|
| `"1"`, `"1.0"` | loads, as format 1 |
| `"1.1"` | `format 1.1 is not supported` |
| `"2"` | `format 2 is not supported` |
| `"1.01"` | `format 1.01 is not supported` |
| `1.0` (unquoted) | `` `schema_version` must be quoted, like "1.0" `` |

## The top level

| field | required | what it is |
|---|---|---|
| `schema_version` | yes | the format version, quoted: see above |
| `metadata` | yes | `game`, `version` and `author`, all text and all required; `name`, optional: see [The title](#the-title); and `imported_from` on an imported template: see Importing a Stream Deck profile |
| `pages` | yes | the pages, at least one; the panel opens on the first |
| `folders` | no | decks of pages that open over the pages: see [Folders](#folders) |
| `sidebar` | yes | the column of buttons beside the pages |
| `background` | no | the default background of every page: see [Backgrounds](#backgrounds) |
| `panel_background` | no | one picture behind the whole panel, the pages and the sidebar: see [Backgrounds](#backgrounds) |
| `grid` | no | the least rows and columns of every page: see [`position`](#position) |
| `effects` | no | the change of page, the press feedback and the long-press feedback: see [Effects](#effects) |
| `gestures` | no | how long a long press and a double tap take: see [Gestures](#gestures) |
| `swipe_disabled_when_locked` | no | whether the lock stops the swipe: see [The swipe and the lock](#the-swipe-and-the-lock) |
| `theme` | no | the theme of the whole panel, by name (`theme: default`), or with its own colours, sizes and timings over it: see [Theming a template](#theming-a-template) |

Any other field is refused, and so is any key written twice anywhere in the template: YAML would
otherwise keep the last one without a word.

## Pages and buttons

`pages` is a list; each page has an `id`, `components`, its buttons (at least one), and may have
its own `background`, its own `grid` and a `name`:

```yaml
pages:
  - id: spells
    name: "Spells"
    components: [ … ]
  - id: travel
    components: [ … ]
```

- `id` is required: the page's name, which `app.go_to_page:<id>` points to. It starts with a
  lower-case letter and holds only lower-case letters, digits and `_`, up to 64 characters, and
  is never `root`: `` `Main` is not a valid page id: it must start with a lower-case letter ``.
- No two pages share an `id`: `` duplicate page identifier: `main` ``.
- `name` is optional: the page's name for people, apart from its `id`. It holds 1 to 24
  characters on one line and is kept as written, spaces included. The sidebar's strip does not
  show it: it is what a screen reader says for the page, and what the visual editor will show.
  An empty name (or only spaces), a longer one or one with a line break is refused, naming the
  page: `` page `world` has an invalid name: it is empty ``; in a folder,
  `` page `party` of folder `marks` has an invalid name: it is longer than 24 characters ``.
- The `name` can have its languages beside it: `name: { en: "Spells", es: "Hechizos" }`. See
  [Languages](#languages).
- `grid` is optional: the least rows and columns of the page, `grid: { rows: 2, cols: 5 }`,
  instead of the template's `grid`. See [`position`](#position).
- The pages are shown in the order they are listed; the first is where the panel opens.

A button:

```yaml
- id: fireball
  position: { row: 0, col: 0, row_span: 2, col_span: 2 }
  keys: "1"
  label: "Fireball"
  image: "images/fireball.png"
```

| field | required | what it is |
|---|---|---|
| `id` | yes | a name for the button, unique in the whole template |
| `position` | yes | its cell in the page's grid, and how many cells it covers |
| `keys`, `action`, `steps`, `hold`, `loop` or `repeat` | at most one of the six | what it does; never two of them. A button with none only shows a source, see [`show`](#show), or a [`widget`](#widget) |
| `long_press` | no | what it does when it is held instead: one of `keys`, `action`, `steps`, `hold` or `loop` |
| `double_tap` | no | what it does when it is tapped twice instead: one of `keys`, `action`, `steps`, `hold` or `loop` |
| `label` | no | its text. Without one, the button shows and is named by its `id` |
| `sublabel` | no | a second, smaller line under the label; never the button's name: see [`sublabel`](#sublabel) |
| `icon` | no | a small image next to the label, or alone with `hide_label` |
| `image` | no | an image that fills the face of the button; an `icon` is drawn over it |
| `hide_label` | no | `true` hides the label from view; it stays the button's name |
| `tone` | no | the colour function the button asks for, like `danger`: see [Tones](#tones) |
| `style` | no | the button's own colours over the theme and its tone |
| `stop_on_key` | no | only with a [`hold`](#hold): `false` keeps it on when its key goes up on the keyboard |
| `show` | no | a value Plinth reads, such as the time, written into its label and its sublabel: see [`show`](#show) |
| `widget` | no | a drawing with its value, such as the load of the CPU as a radar: see [`widget`](#widget) |

### `position`

- `row` and `col` are the button's first cell, counted from 0 at the top left.
- `row_span` and `col_span` are how many rows and columns it covers from there, 1 or more;
  both are 1 when absent. They have no largest value: the only limit is that the page fits the
  panel. Spans are only for page buttons.
- Two buttons of a page cannot cover the same cell:
  `` components `a` and `b` share a cell on page main ``, naming the page by its `id`.
- The page is laid out in one of two ways, chosen in **Plinth settings**:
  - **Fill screen**, the default: the page's own rows and columns stretch over the whole page
    area, and the icon and the text grow with the button; a cell with no button is left blank,
    with no empty slot drawn. This layout sizes the keys itself: the key size does not count.
  - **Fixed keys**: a grid of **square keys** of one size, as many as fit the panel, centred on
    the page; a cell with no button shows as an empty slot, seen but not a button. The key size
    is the side of every key.

  The key size only counts with **Fixed keys**. It is the `Key size` chosen in **Plinth
  settings** (`Small` 64px, the default, `Medium` 80px or `Large` 96px), or the largest smaller
  one with which every page and folder of the template fits; or the theme's `size.button.min` if
  that is larger: `size.button.min` is the floor, so a template that asks for bigger buttons
  keeps them. A template is checked the same way in both layouts, with `Small` keys.
- How many keys of side `key` fit; what a page can use, in either layout, is what fits with
  `Small` keys:
  `⌊(width − size.sidebar.width − 2·size.page.padding + size.page.gap) /
  (key + size.page.gap)⌋` columns and `⌊(height − 2·size.page.padding + size.page.gap) /
  (key + size.page.gap)⌋` rows. In the 900×300 window with the default sizes that is 10×4
  `Small` keys, 8×3 `Medium` keys and 7×2 `Large` keys.
- A page's grid is as large as its farthest button: the largest `row + row_span` rows and
  `col + col_span` columns, and never less than its `grid`, so a page of few buttons does not
  stretch them over the whole page with **Fill screen**:

  ```yaml
  grid: { rows: 2, cols: 5 }      # every page, the root's and each folder's
  pages:
    - id: games
      components: [ … ]           # three buttons in a row: still 2×5, keys of the usual size
    - id: wide
      grid: { rows: 1, cols: 3 }  # this page's own, instead of the template's
      components: [ … ]
  ```

  `grid` at the top level holds for every page, the root's and each folder's; `grid` on a page
  replaces it for that page. `rows` and `cols` are 1 or more, with no largest value: the only
  limit is that the page fits the panel. Both are required. A button beyond the `grid` makes
  the page larger, never smaller. A page with no `grid` of its own or above is as large as its
  farthest button. A page or a `grid` that needs
  more rows or columns than fit is **rejected, not cut**, and shows as `(invalid)` with its
  reason, the same as for buttons (the exact sums are in
  [Theming a template](#the-template-has-to-fit-the-panel)). The key size chosen never
  makes a template `(invalid)`: one that fits `Small` keys is taken with any.
- A template is checked against the size of the panel as it is: 900×300 as a window, or the
  chosen display in full screen, in its scaled pixels (see **Where the panel goes** in
  Using Plinth). The same template can fit a full-screen
  display and not the window, so 900×300 is the size to aim for when a template is meant to be
  shared.

### `keys` and `action`

- **A button presses when it is released:** when the finger or the mouse button that went down
  on it comes up, once, however long it was held, unless it has a [`long_press`](#long_press)
  or a [`double_tap`](#double_tap).
  Released outside the button, or with the press cancelled (a swipe), it fires nothing. Only the main mouse button presses; from the keyboard, `Enter` or `Space` on a
  focused button presses it too.
- **`keys`** is what the button presses, as literal keys: one step (`"m"`), a chord with `shift`,
  `ctrl`, `alt` or `win` (`"shift+1"`, `"win+d"`), or a list of up to 16 steps sent in order,
  30 ms apart (`["c", "b"]`). A modifier written twice in a chord is refused. The keys are:
  - letters, digits, `f1` to `f24`, `space`, `enter`, `esc`, `tab`, `backspace` and the
    punctuation keys of the main block;
  - `iso`, the key between the left shift and `z` that European keyboards have and those of the United
    States lack: `<` on a Spanish or a German one;
  - the modifiers `shift`, `ctrl`, `alt` and `win` (the left-hand ones), and `rshift`, `rctrl`
    and `ralt`, which are keys of their own and never modifiers of a chord (`ralt+a` is
    refused);
  - the arrows `up`, `down`, `left` and `right`, and `home`, `end`, `pageup`, `pagedown`,
    `insert` and `delete` (the keys of the navigation block, not the numpad's:
    `["left", "shift+right"]`, `hold: "up"`);
  - the numpad: `num0` to `num9`, `nummultiply`, `numminus`, `numplus`, `numdivide`,
    `numdecimal` and `numenter`, its operators written in words because `+` joins the keys of
    a chord;
  - `capslock`, `numlock`, `scrolllock`, `printscreen` and `menu`;
  - the media keys `mute`, `volumedown`, `volumeup`, `playpause`, `nexttrack`, `prevtrack` and
    `stop`.
- **Some keys do what the keyboard does with them:**
  - `ralt` comes as AltGr with a layout that has it (a left Ctrl and the right Alt);
  - `printscreen` opens the Snipping Tool on Windows 11 by default and copies nothing; on Linux
    it is SysRq, so `alt+printscreen` held leaves Alt+SysRq down and a key typed then may run a
    command of the kernel's SysRq, if it is on;
  - `win` alone opens Start, and `alt` or `menu` alone leave the window in front in its menu;
    a `hold: "win"` keeps Win down until the button's next gesture, so every key typed then is
    a Win shortcut;
  - with Num Lock on, Windows can turn `shift+num8` into the navigation key (`up`);
  - the media keys act on Windows, on the player it picks, not on the game.
- **A chord takes its time:** its modifiers go down 40 ms before the key, the key stays down
  40 ms, and the modifiers come up 40 ms after it, so a game that reads the keyboard once per
  frame sees them. A chord takes 120 ms, and the next step of a list starts 30 ms after it ends
  (`["shift+1", "2"]` sends the `2` at 150 ms). A key without modifiers goes down and up at
  once, as before. The template says nothing about it.
- **`action`** is one of the panel's own actions or a named game action:
  - `app.next_page`, `app.prev_page` and `app.go_to_page:<id>`, which goes to the page with that
    `id` (`app.go_to_page:spells`; a page the template does not have is refused:
    `invalid page reference: boss`);
  - `app.open_folder:<id>`, which opens the folder with that `id` (`app.open_folder:tools`; a
    folder the template does not have is refused: `invalid folder reference: boss`);
  - `app.back`, which closes the folder on top and goes back to where it was opened from;
  - `app.home`, which closes every folder and goes back to the page of `pages` it was opened
    from;
  - `app.toggle_lock` (the lock: while it is on, the buttons it blocks do nothing; by default
    the page cannot change, see [`disabled_when_locked`](#disabled_when_locked));
  - `app.switch_sidebar` (moves the sidebar to the other side, and Plinth remembers it: the same
    choice as **Sidebar side** in Plinth settings);
  - `app.toggle_mouse_guard` (keeps the mouse off the panel, or lets it in again, and Plinth
    remembers it: it is on until it is turned off, and acts only while the panel is full screen on
    a display that is not the main one. The button shows pressed while it is on, whether or not it
    acts at that moment. It is the same choice as **Keep the mouse off the panel** in Plinth
    settings);
  - `app.quit` (closes Plinth; refused while the panel is locked, unless the template says otherwise);
  - `app.launch:<name>`, which opens the launcher of that name (`app.launch:discord`): an
    application or a link defined in your [`launchers.json`](#launchers), never in the template.
    A name is 1 to 32 lower-case letters, digits, `_` or `-`, starting with a letter or a digit;
    any other is an unknown action: `` unknown action: `app.launch:Notes` (not in the catalog) ``;
  - an action of a game, `<game>.<action>`, for a game whose own keys Plinth can read. It reads
    those of none yet, so every one is refused: write the key with `keys`.

  Any other action is refused: `` unknown action: `game.nope` (not in the catalog) ``.

### `steps`

A button can do several things in one press with `steps` instead of `keys` or `action`: hold a
key, send keys, wait, send a game action, move the panel, in order.

```yaml
- id: mount
  position: { row: 0, col: 0 }
  label: "Mount"
  steps:
    - keys: "shift+m"
      hold_ms: 800
    - wait_ms: 200
    - keys: ["c", "b"]
    - action: "app.next_page"
```

- **Each step does one thing:** `keys` (with an optional `hold_ms`), `wait_ms` or `action`, never
  two of them.
  - `keys` is written as a button's `keys`: one key or chord, or a list of up to 16 tapped 30 ms
    apart.
  - `hold_ms` keeps a single key or chord down that many milliseconds instead of tapping it. A
    held chord still waits 40 ms for its modifiers before its key and after it, so
    `shift+m` held 800 ms takes 880 ms. It does not take a list:
    `` `held` holds a list of keys; `hold_ms` takes a single key or chord ``.
  - `wait_ms` pauses before the next step.
  - `action` is a game action, sent with the game's keys as a game button sends them, or a panel
    action (`app.*`), applied when the step is reached. `app.quit`, `app.toggle_lock`,
    `app.toggle_mouse_guard` and `app.launch` can only be the whole `action` of a gesture, never
    a step:
    `` `x` cannot have `app.quit` in its steps ``, `` `x` cannot have `app.launch` in its steps ``.
    A `loop`'s steps are steps too, so it gives the same message.
- **The time between steps:** a step that sends keys (`keys` or a game action) starts 30 ms after
  the one that sends keys right before it ends; a wait takes the place of that gap, so after
  `wait_ms: 200` the next keys go out 200 ms after the last ones ended. A panel action takes no
  time and keeps the gap. The example sends `c` at 1080 ms and `b` at 1110 ms, and then
  goes to the next page.
- **The limits:**
  - from 1 to 16 steps;
  - `hold_ms` and `wait_ms` from 1 to 3000;
  - the last step cannot be a wait, which would do nothing:
    `` `idle` ends its steps with a wait, which does nothing ``;
  - the whole press, counting its keys, holds, gaps and waits, takes at most 3000 ms, and the
    message says how long it takes: `` `slow` takes 3030 ms, more than the 3000 ms a press may
    take ``. A game action counts as a tap here; if the game's real keys for it make the press
    longer, the press is refused when tapped and sends nothing:
    `` the press takes 3030 ms, more than the 3000 ms a press may take ``.
- **A key or an action it cannot read names the step,** counted from 1:
  `` `combo` step 2: unknown key name `nokey` in `nokey` ``,
  `` `combo` step 2: unknown action: `game.nope` (not in the catalog) ``.
- **All or nothing:** before anything is sent, every game action of the steps must have keys and
  every panel action must go through from where the panel is, applied in order (`app.next_page`
  on the last page does not). If one does not, the press sends nothing, and the button shows
  dimmed while a panel step cannot go through.
- **Nothing stays down:** if a key cannot be sent halfway, every key still down is released
  before the error.
- **Another press meanwhile:** a press can take up to 3 seconds, and by default a tap made
  while it runs, on this button or another, is dropped and sends nothing. See
  [`block_other_presses`](#block_other_presses).
- **The lock:** by default a button with `steps` works while the panel is locked, like a key, unless
  one of its steps moves through the pages or the folders (`app.next_page`, `app.prev_page`,
  `app.go_to_page`, `app.open_folder`, `app.back`, `app.home`): then it is blocked, like those
  buttons. `disabled_when_locked` decides for the whole button, its panel steps too.
- **Folders:** on a folder's page, a button with `steps` closes the folder as its `after_press`
  says only if none of its steps is a panel action; one that has one already chose where the
  panel goes. An `app.open_folder` in a step makes its folder reachable, and an `app.back`,
  `app.home` or `app.go_to_page` in a step is a way back.

### `hold`

A button can press a key and leave it down, such as an autorun: `hold` takes one key or chord,
written as in `keys`, instead of `keys`, `action` or `steps`.

```yaml
- id: autorun
  position: { row: 0, col: 3 }
  hold: "w"
  label: "Autorun"
```

- **One gesture holds, the next lets go:** a tap puts the key down, its modifiers 40 ms before
  it as in `keys`, and leaves it there. The next gesture of the button, a tap, a long press or a
  double tap, lets it go (the key first, then its modifiers 40 ms later) instead of firing its
  own action. A `long_press` or a `double_tap` can be the `hold` too, written as the button's
  own: `long_press: { hold: "shift+w" }`.
- **What else lets it go:** turning the lock on, another template and closing Plinth. Changing
  page does not: the key stays down while another page is on screen.
- **One key or chord:** a list is refused, `` `x` holds a list of keys; `hold` takes a single
  key or chord ``. A button has at most one `hold`, [`loop`](#loop) or [`repeat`](#repeat),
  counting its tap, its `long_press` and its `double_tap`:
  `` `x` can have only one of `hold`, `loop` or `repeat` ``.
- **The lock and folders:** a `hold` goes through the lock as keys do, unless
  `disabled_when_locked` says otherwise, and letting a held key go is never stopped by the lock.
  On a folder's page it never closes the folder, so its button can be tapped again.
- **Let go on the keyboard:** while Plinth holds the key it reads it every 50 ms, and if it goes up
  on the keyboard, as when the user taps it there, the button stops showing it as on within
  150 ms, and the next gesture holds it again. Plinth never sends that key, already up; of a
  chord such as `shift+w` it lets go of the modifiers it put down, so none stays down. Only the
  key is read, not its modifiers. Two readings in a row must see it up, so one alone
  right after it went down changes nothing. `stop_on_key: false` keeps the button on until its
  next gesture, whatever the keyboard does. `stop_on_key` is only for a button with a `hold`, on
  its tap or on a gesture: `` `x` has `stop_on_key` but does not hold a key ``. Plinth reads the
  keyboard only on Windows; elsewhere a key always reads down.
- **What it shows:** as the template's [`effects.hold`](#effects) says: with `glow`, the default,
  a held button has a fixed border of `color.button.background.toggled`.
- **A gesture that waits:** a gesture that comes while a press that blocks the others runs (up to
  3 seconds with `steps`) is dropped, as any press is, and the key stays down: tap it again.

### `loop`

A button can send something over and over until it is tapped again, such as a key to gather:
`loop` takes `keys` or `steps`, written as the button's own, and `every_ms`, instead of `keys`,
`action`, `steps` or `hold`.

```yaml
- id: farm
  position: { row: 0, col: 2 }
  loop: { keys: "f", every_ms: 1500 }
  label: "Farm"
- id: rotation
  position: { row: 1, col: 2 }
  keys: "r"
  double_tap:
    loop:
      every_ms: 2000
      steps:
        - keys: "1"
        - wait_ms: 250
        - keys: "p"
```

- **One gesture starts, the next stops:** a tap sends the loop's keys or steps at once, and again
  every `every_ms`, away from the press, while the panel goes on working. The next gesture of the
  button, a tap, a long press or a double tap, stops it instead of firing its own action: a round
  that is halfway lets go at once of the keys it holds and sends nothing more, so no key stays
  down. A `long_press` or a `double_tap` can be the
  `loop` too, written as the button's own: `double_tap: { loop: { … } }`.
- **`every_ms`:** from the start of one round to the start of the next, at least 10 and with no
  most: `` `x` repeats every 5 ms; the least is 10 ms ``. A round that takes longer than
  `every_ms` starts the next as soon as it ends. Rounds keep to their planned times: one that
  starts a few milliseconds late does not push back the ones after it.
- **What it sends:** `keys` as a button's `keys`, or `steps` of keys, game actions and waits, as
  a button's [`steps`](#steps). No panel action: `` `x` cannot have `app.next_page` in its loop ``.
  A round takes at most 3000 ms, as a press: `` `x` takes 3030 ms, more than the 3000 ms a press
  may take ``. A game action with no key stops the gesture before the loop starts.
- **What else stops it:** turning the lock on, another template, closing Plinth, and a send that
  fails, which lets go of what that round put down. Changing page does not.
- **One per button:** a button has at most one `hold` or `loop`, counting its tap, its
  `long_press` and its `double_tap`: `` `x` can have only one of `hold`, `loop` or `repeat` ``.
- **The lock and folders:** a `loop` goes through the lock as keys do, unless
  `disabled_when_locked` says otherwise, and stopping it is never stopped by the lock. On a
  folder's page it never closes the folder.
- **What it shows:** as the template's [`effects.loop`](#effects) says: with `pulse`, the default,
  a running button's border of `color.button.background.toggled` beats once a round, but never
  more than twice a second (once every 500 ms for any `every_ms` under 500), and stays fixed with
  **Reduce motion**.
- **A gesture that waits:** a gesture that comes while a press that blocks the others runs is
  dropped, as any press is, and the loop goes on: tap it again. A loop's keys and a press's can
  interleave if they come at the same moment.

### `repeat`

A button can send its keys for as long as the finger or the mouse stays on it, as a key held on a
keyboard repeats: `repeat` takes `keys`, written as the button's own, and `every_ms`, instead of
`keys`, `action`, `steps`, `hold` or `loop`.

```yaml
- id: zoom
  position: { row: 2, col: 1 }
  repeat: { keys: "shift+z", every_ms: 120 }
  label: "Zoom"
```

- **While it is held:** the keys go out as the finger or the mouse button goes down on it, and
  again every `every_ms`, away from the press, while the panel goes on working. They stop when
  it lifts, when it leaves the button or the browser cancels it (a finger that slides off to
  scroll), and, for a lift the panel lost, a moment after the last finger leaves the panel. The
  lift is no tap: nothing more goes out.
- **`Enter` and `Space`:** on a focused button they send the keys once, as a tap, and start
  nothing.
- **`every_ms`:** from the start of one send to the start of the next, at least 10 and with no
  most: `` `x` repeats every 5 ms; the least is 10 ms ``. Keys that take longer than `every_ms`
  start the next send as soon as they end.
- **Only on the tap:** a button with a `repeat` has no `long_press` or `double_tap`, since its
  keys go out as soon as it is touched:
  `` `x` repeats while held, so it cannot have a long_press or a double_tap ``. Nor a `hold` or a
  `loop`.
- **What else stops it:** turning the lock on, another template, closing Plinth, and a send that
  fails, which lets go of what that send put down. Changing page does not.
- **The lock and folders:** a `repeat` goes through the lock as keys do, unless
  `disabled_when_locked` says otherwise. On a folder's page it never closes the folder.
- **What it shows:** while it runs, as a [`loop`](#loop) does, as the template's
  [`effects.loop`](#effects) says: with `pulse`, the default, its border beats once every
  `every_ms`, never more than twice a second, and stays fixed with **Reduce motion**.
- **The end is never dropped:** a press that comes while a press that blocks the others runs is
  dropped, and so is a `repeat` that starts then; but the end of a `repeat` always gets through,
  as soon as that press ends. A repeat's keys and a press's can interleave if they come at the
  same moment.

### `long_press`

A button can do something else when it is held: `long_press` takes exactly one of `keys`,
`action`, `steps`, `hold` or `loop`, written as the button's own.

```yaml
- id: fireball
  position: { row: 0, col: 0 }
  keys: "1"
  long_press: { keys: "shift+1" }
  label: "Fireball"
```

- **Held 400 ms, it fires:** with the finger or the mouse button still on the button for the
  template's [`long_press_ms`](#gestures) (400 ms unless it says otherwise), the long press fires
  at that moment, and lifting after it fires nothing more. Lifted before, the press
  is a tap, sent when it lifts. A button without `long_press` never waits: it taps when it
  lifts, however long it was held.
- **What cancels it:** a finger or the mouse that leaves the button before the time, or a swipe
  that started on it; the lift of that swipe is no tap either. `Enter` and `Space` on a focused
  button are always a tap.
- **What it can do:** anything a tap can, with the same rules and limits (a `steps` of at most
  3000 ms, whose errors name the button), except quitting, the lock and the mouse guard:
  `` `x` cannot have `app.quit` in its long_press ``,
  `` `x` cannot have `app.toggle_mouse_guard` in its long_press ``. The quit button, the lock
  toggle and the mouse button take no long press:
  `` `quit` takes only a tap, so it cannot have a long_press ``.
- **The lock:** `disabled_when_locked` holds for every gesture of the button. Without it, the
  long press follows the default of its own action: on a key whose long press is
  `app.next_page`, the tap's keys go out while the panel is locked and the long press does
  nothing. A long press the lock stops sends nothing.
- **Folders:** on a folder's page, `after_press` follows what fired: a long press that sends keys
  closes the folder as its `after_press` says, one that moves the panel does not. A long press
  with `app.open_folder` makes its folder reachable, and one with `app.back`, `app.home` or
  `app.go_to_page` is a way back. `block_other_presses` is the button's, for both.
- **What it shows:** as the template's [`effects.long_press`](#effects) says. With `fill`, the
  default, while the button is held a layer of `color.button.background.toggled` at 40 % rises
  from its bottom over the `long_press_ms`, with any `press` effect, and it flashes when the
  long press fires. With **Reduce motion**, or the system's when Plinth follows it, nothing
  rises: it only flashes. A long press that would not go through now (the lock) shows nothing.

### `double_tap`

A button can do something else when it is tapped twice: `double_tap` takes exactly one of
`keys`, `action`, `steps`, `hold` or `loop`, written as the button's own, as `long_press` does.

```yaml
- id: frost_nova
  position: { row: 0, col: 2 }
  keys: "2"
  double_tap: { keys: "p" }
  label: "Frost nova"
```

- **Two taps in time fire it:** a second tap within the template's
  [`double_tap_ms`](#gestures) (300 ms unless it says otherwise) of the first fires the double
  tap, and neither tap is sent. The time counts from the first lift to the second.
- **A single tap waits:** on a button with `double_tap`, a tap alone is sent once
  `double_tap_ms` has passed with no second tap. Only that button waits: a button without
  `double_tap` taps when it lifts, also if it has a `long_press`. `Enter` and `Space` on a
  focused button are always a tap, at once.
- **With a long press:** a button can have both. Held for `long_press_ms`, the long press
  fires, and its lift is no tap; lifted before, it is a tap that waits for a second one.
- **What cancels it:** a lift outside the button, or the lift of a swipe that started on it, is
  no tap, so it is neither the first nor the second of a double tap.
- **The rest, as `long_press`:** anything a tap can, with the same rules and limits, except
  quitting, the lock and the mouse guard: `` `x` cannot have `app.quit` in its double_tap ``, and
  the quit button, the lock toggle and the mouse button take none. `disabled_when_locked`, `after_press`, the references and
  `block_other_presses` work as for a [`long_press`](#long_press). A double tap shows nothing
  while the first tap waits.

### `label`, `icon`, `image` and `hide_label`

A button shows a label, an icon, an image, or a combination:

| you write | the button shows |
|---|---|
| `label` | the text |
| `label` + `icon` | on a page key with **Fixed keys**, the icon above the text, both centred, the icon at 45 % of the key's side and the text on one line; with **Fill screen**, the icon above the text, or the icon beside the text on a button at least 1.5 times as wide as it is tall, both growing with the button (the icon up to 160px, the text up to 48px on two lines); in the sidebar, the icon above the text and growing with the button, or beside it and of a fixed size on a button at least 1.5 times as wide as it is tall, with the text on one line |
| `label` + `icon` + `hide_label: true` | the icon alone, larger, in the middle |
| `label` + `image` | the image over the whole face, and the text on a dark strip at the bottom (`color.button.background.rest` at 75 %) so it reads on any picture |
| `label` + `image` + `hide_label: true` | the image alone |
| `label` + `icon` + `image` | the image over the whole face and, over it, the icon and the text as with `label` + `icon`, with no dark strip |
| `label` + `icon` + `image` + `hide_label: true` | the image over the whole face and, over it, the icon alone, larger, in the middle |

- **`icon` and `image` go together**: the image fills the face and the icon is drawn over it, a
  named icon in the colour of the button's icon and a file in its own. The text under the icon
  has no dark strip: it reads on the picture by the theme's `color.label.shadow`, so with a
  theme that has none, as `default`, a light picture can make it hard to read.
- **`hide_label` hides, it does not remove.** The label stays the button's accessible name, the
  one a screen reader reads. Without a `label`,
  the name is the `id`.
- The image is cropped to the face inside the border, never stretched; the icon is scaled to fit
  its box, never cropped.
- **A chip behind the icon.** The theme, a [`style`](#style), a face or a [tone](#tones) may put
  a circle of colour behind any icon, its chip, transparent unless one of them gives it a colour:
  see [The chip behind the icon](#the-chip-behind-the-icon).
- Both are paths to images in the template's folder: see [Images](#images). An `icon` may
  instead name one of the icons Plinth brings, `icon: "lucide:swords"` or
  `icon: "game:delapouite/backpack"`, drawn in the colour of the button's text: see
  [Icons Plinth brings](#icons-plinth-brings).

### `sublabel`

A page button can have a second line under its label, smaller, for what goes with it: the
shortcut it sends, or the name of the reading it shows.

```yaml
- id: save
  position: { row: 0, col: 0 }
  keys: "ctrl+s"
  label: "Save"
  sublabel: "Ctrl+S"

- id: cpu
  position: { row: 0, col: 1 }
  label: "{value}%"
  sublabel: { en: "CPU", es: "Procesador" }
  show: { source: system.cpu }
```

- **Under the label, smaller.** The label and the sublabel are drawn together where the label
  goes: under the icon on a page key, beside it on a wide **Fill screen** key, and on the dark
  strip at the bottom of a button with an `image` and no `icon`. The sublabel is
  `font.sublabel.size`, 12px by default (a template's `theme` may set 8px to 24px), on one line
  cut with an ellipsis; with **Fill screen** it grows with the button, up to 30px. That it comes
  out smaller than the label is down to the values, 12px against the label's 16px by default:
  the ranges do not enforce it.
- **In its own colour, which follows the text.** It is
  [`color.button.secondary.text.rest`](#the-sublabel), and `.toggled` on a toggle that
  is on. A `style`, a face or a [tone](#tones) that changes the text changes the sublabel too.
- **It is never the button's name.** The name is still the `label`, or the `id` without one; a
  screen reader reads the sublabel after it, as the button's description, and on a button with
  no tap too.
- **`hide_label` hides both lines.** The label stays the name and the sublabel the description.
- **`{value}`** is written into it as into the label, on a button with [`show`](#show). A face
  of `show` can give its own `sublabel`, and both can have their [languages](#languages) beside them.
- **Only on a page button**, the [quit button](#the-quit-button) too. A sidebar button with one is refused:
  `` `lock` is in the sidebar, which does not allow `sublabel` ``.

### Languages

Every text of a template can have its languages beside it: the `label` and the `sublabel` of a
button and of its [faces](#show), the `name` of a page or a folder, and the [title](#the-title) of the
template. The title is seen in the language of Plinth.

```yaml
- id: jump
  position: { row: 0, col: 0 }
  keys: "space"
  label: { en: "Jump", es: "Saltar", fr: "Sauter" }

- id: city
  position: { row: 0, col: 1 }
  keys: "h"
  label: "Stormwind"
```

- **A text written alone is the same in every language**, like `Stormwind`: a proper name, or the
  text of a template that is only for you.
- **With languages, English is required** and the others are up to you, as many as you want. Any
  English will do, `en`, `en-US` or `en-GB`: it is the one shown where another language is missing.
  Without it the template does not load:
  `` `jump` has a text by language without English; add `en` ``.
- **A language is written** `es`, `es-ES`, `pt-BR` or `zh-Hans`: two or three lower-case letters,
  then its script and its region if it has them. Any other spelling is refused by the schema, which
  says where.
- **One language for the whole template.** It is the first the template has of these: the one you
  picked in Plinth settings, the ones of Windows in their order, and English. A language counts in any
  of its variants, `pt-BR` for a Windows in `pt-PT`, but never in another script. A text that does not
  have it is shown in English, so among the texts with languages a panel mixes the one chosen only
  with English. Plinth translates nothing by itself.
- **Template check says which languages it has**, and how many
  texts each one lacks.
- **A text is read in its own direction**: one in Arabic or Hebrew goes from right to left inside its
  button.
- **Numbers follow the language of the template**: 24.0 GB in English is 24,0 GB in Spanish. Dates and
  times are as their `format` writes them.
- **A name follows the rules of a `name`** in each language, and what it breaks ends with it:
  `` page `spells` has an invalid name: it is empty (language `es`) ``.

#### Keys that change by language

Some applications translate their shortcuts: Notepad in Spanish selects everything with Ctrl+E,
not Ctrl+A, and finds with Ctrl+B. The keys of any gesture can have their languages beside them too:

```yaml
- id: select_all
  position: { row: 0, col: 0 }
  keys: { en: "ctrl+a", es: "ctrl+e" }
  label: { en: "Select all", es: "Seleccionar todo" }

- id: bold
  position: { row: 0, col: 1 }
  keys: { en: "ctrl+b", es: "ctrl+n" }
  long_press: { keys: { en: "ctrl+i", es: "ctrl+k" } }
  label: { en: "Bold", es: "Negrita" }
```

- **Where**: in `keys`, `action`, `steps` and `hold`, and in the `keys` of a `loop` or a `repeat`, on a
  tap, a `long_press` or a `double_tap`. Not in the faces of a button.
- **They follow the first language of Windows**, and not the one you pick in Plinth settings: the keys
  depend on the application that gets them. With Windows in Spanish and Plinth in English, the button
  above reads "Select all" and sends Ctrl+E.
- **English is required**, as in the texts, and the others are up to you:
  `` `bold` has keys by language without English; add `en` ``.
- **Each language is checked with the same rules.** Plinth checks the template as it is in each
  language it has, with every rule of this page, after it checks it as it is written. What fails there
  has its usual message followed by the language:
  `` invalid folder reference: boss (language `es`) ``. So a folder whose only `app.back` sends
  keys in Spanish has no way back in Spanish, and is refused.

#### Templates written before

The texts and the keys of a button, and the name of a page or a folder, could only be translated in
`languages`, and they still can:

```yaml
- id: select_all
  position: { row: 0, col: 0 }
  keys: "ctrl+a"
  label: "Select all"
  languages:
    es: { keys: "ctrl+e", label: "Seleccionar todo" }
```

An entry gives a `label`, a `sublabel` and one of `keys`, `action` or `steps`, for the tap alone; on a page
or a folder, a `name`. In a language with keys, a tap that is a `hold`, a `loop` or a `repeat` sends them
once, as a tap. What it does not give is the button's own. A button cannot be written both ways:
`` `select_all` has `languages` and a text by language; write it one way ``.

Those templates load and are shown as always. When nothing in a template has its languages beside it,
nobody says which language its own texts are in, so only the first language counts, the one you picked
or the first of Windows, exact (`es-ES`) or its base (`es`); if the template does not have it, every text
is as it is written.

The languages of Windows are those of its interface, in the order you put them, read when Plinth
starts (on other systems, the `LANG` variable: `es_ES.UTF-8` is `es-ES`).

### `show`

A button can show a value Plinth reads itself, written into its label where the label says
`{value}`:

```yaml
- id: clock
  position: { row: 0, col: 0 }
  label: "{value}"
  show: { source: clock }

- id: date
  position: { row: 0, col: 1 }
  label: { en: "Today {value}", es: "Hoy {value}" }
  show: { source: clock, params: { format: "dd/MM/yyyy" }, every_ms: 60000 }

- id: cpu
  position: { row: 0, col: 2 }
  label: "CPU {value}%"
  show: { source: system.cpu }

- id: memory_gb
  position: { row: 0, col: 3 }
  label: "{value} GB"
  show: { source: system.memory, params: { unit: gb } }

- id: full_screen
  position: { row: 1, col: 1 }
  keys: "f11"
  label: { en: "Full screen", es: "Pantalla completa" }
  show:
    source: self.toggle
    states:
      - value: on
        label: { en: "Exit full screen", es: "Salir de pantalla completa" }
```

- **`source`** says where the value comes from, from Plinth's closed catalogue. Any other is
  refused by the schema.

  | `source` | `{value}` | `params` | `every_ms` when absent |
  |---|---|---|---|
  | `self.toggle` | the state of the button itself, `on` or `off`, never translated | none | never read: see [A button of two states](#a-button-of-two-states) |
  | `clock` | the local time of Windows | `format` | 1000 |
  | `system.cpu` | the load of the whole CPU since it was last read, a whole number from 0 to 100 | none | 2000 |
  | `system.memory` | the memory in use, a whole number from 0 to 100, or the GB in use with one decimal (`7.0`) | `unit` | 2000 |

  Percents and GB are rounded to the nearest, a half up, and a GB is 1024³ bytes. The first
  reading of the CPU after its button comes back on screen is the load since it was last read,
  which may be minutes; the next one is the load of its last `every_ms`.
- **`params`** holds what the source takes. `clock` takes `format`, how it writes the time:
  `HH` (the hour, 00 to 23), `mm`, `ss`, `dd`, `MM` and `yyyy`, with `:`, `/`, `-`, `.` or a
  space between them; `HH:mm` when absent. There are no names of days or months: they depend
  on the language. Anything else in it is refused:
  `` `clock` has the clock format `hh:mm`; it is written with HH, mm, ss, dd, MM, yyyy and `:`, `/`, `-`, `.` or a space ``.
  `system.memory` takes `unit`: `percent`, the default, or `gb`. `self.toggle` and `system.cpu`
  take none. A param given to a source that does not take it is refused:
  `` `clock` gives `unit` to `clock`, which does not take it ``.
- **`every_ms`** is how often the value is read again, from 500 to 60000 milliseconds; when
  absent, 1000 for `clock` and 2000 for `system.cpu` and `system.memory`; `self.toggle` is never
  read. Only the buttons of the page on screen and of the sidebar are read: a
  button that comes on screen is read at once, and then every `every_ms`. The panel is redrawn
  only when what a button shows changes, so a clock in `HH:mm` redraws once a minute.
- **`{value}` goes in the `label`**, the button's own and those of its `languages`, so it is
  translated as any label, and in the [`sublabel`](#sublabel) the same way. A label without
  `{value}` does not show the value; `{value}` on a
  button without `show` shows as it is written. A button with `show` and no `label` shows its
  `id`. A value not read yet, or that cannot be read, shows as an en dash (`–`): on a system
  other than Windows, always.
- **A button with `show` may have no tap.** Without `keys`, `action`, `steps`, `hold`, `loop` or
  `repeat`, it only shows: it is drawn as any button, with its `icon` or `image`, but it is not
  pressed, the lock never dims it, and a screen reader reads it as an image named by its label,
  with its sublabel as its description.
  A button with neither a tap, `show` nor a [`widget`](#widget) is refused:
  `` `map` neither fires anything nor shows a source ``. One without a tap has no `long_press`
  or `double_tap` either, but for one with a `widget`:
  `` `clock` has a `long_press` or a `double_tap` and no tap ``, and no
  language gives it one: `` `clock` has no tap and its language `es` gives one ``.
- **With a tap, it shows and presses** as any button, but not with a tap that keeps running or
  that is a panel action:
  `` `clock` cannot `show` a source and `hold`, `loop` or `repeat` `` and
  `` `clock` cannot `show` a source: its tap is a panel action ``. So the quit button never shows
  one, and [the lock and the mouse button](#a-button-of-two-states) only show whether they
  are on, with `self.toggle`.
- **`states` gives the button faces** that the reading chooses, from 1 to 8, for `system.cpu`
  and `system.memory` with `when`, and for `self.toggle` with `value` (see
  [A button of two states](#a-button-of-two-states)):

  ```yaml
  - id: cpu
    position: { row: 0, col: 2 }
    keys: "ctrl+shift+esc"
    label: "CPU {value}%"
    show:
      source: system.cpu
      states:
        - when: { above: 80 }
          label: { en: "Busy {value}%", es: "Ocupada {value}%" }
          style: { color.button.background.rest: "#7a1f1f" }
        - when: { below: 10 }
          icon: "icons/moon.png"
  ```

  - **`when`** is the condition of a face: exactly one of **`above`** or **`below`**, a whole
    number from 0 to 100000. `above: 80` is a reading greater than 80 and `below: 30` one less
    than 30; with `unit: gb` the GB are compared with their decimal, so `above: 24` takes 24.1
    and not 24.0. The first face whose condition the reading meets is the one shown; with none,
    or with a value not read yet or that cannot be read, the button is as it is written outside
    `show`.
  - **A face can change** the `label` and the `sublabel` (each with `{value}` as the button's),
    the `icon`, the `image`,
    the `tone`, instead of the button's, the `style`, merged over the button's own token by
    token, and what the next tap sends, with
    one of `keys`, `action` or `steps`. What it does not say is the button's. The `long_press`
    and the `double_tap` do not change with the face.
  - **Its `label` and its `sublabel` can have their languages beside them**, as the button's.
    The text shown is, first to last: the face's in the language of the template, the face's
    own, the button's in that language, the button's own.
    The tap goes the same way: the face's, if it gives one; else the language's; else the
    button's.
  - **A face keeps the rules of the button.** Its tap only sends keys: a game action, `keys` or
    `steps` without a panel action. One that does not is told with its number, counting from 1:
    `` `cpu` has a state whose tap is a panel action; a state only sends keys (state 2) ``. A button
    without a tap gets none from a face: `` `cpu` has a state with a tap and no tap of its own ``.
    `clock` shows text, so it has no faces: `` `clock` has `states` for `clock`, which shows text ``.
    Each source takes its own condition: `` `mode` has a state with `when` for `self.toggle`, which takes `value` ``
    and `` `cpu` has a state with `value` for `system.cpu`, which takes `when` ``.
    Plinth checks the whole template again with every button in its first face, then in its
    second, and so on, with the same rules as any button, and an error there ends with the
    face, counting from 1: `` `cpu` takes 3030 ms, more than the 3000 ms a press may take (state 2) ``.
    So a face can put an `icon` on a button with an `image`, or an `image` on a button with an
    `icon`, and the two are drawn stacked, as on a button with both; a face cannot take either
    away, nor put a `sublabel` in the sidebar.
- **A reading never fires anything.** It only changes what the button shows, and which keys
  the next tap sends; every key still starts with a human gesture.

#### A button of two states

`source: self.toggle` gives a button a state of its own, `on` or `off`, that switches with each
tap, and its faces say how it looks and what it sends in each one, with **`value`**: `on` or
`off`.

- **It starts `off`** with each template loaded: when Plinth opens, and when another template is
  chosen. It is not kept between sessions. Before the first tap there is no state, which counts
  as `off`, so a `value: off` face is shown from the start. `{value}` writes `on` or `off`, as
  they are, in every language.
- **Only a tap that goes out switches it.** It does not switch when the lock refuses the tap,
  when a key fails to go out, nor when the tap only stops what the button keeps running (a
  `hold` of its `long_press`, for one). A `long_press` or a `double_tap` fire their own action
  and leave the state as it is.
- **It stays** when the page or the folder changes, when the lock goes on or off, and when the
  launchers or the language change.
- **It does not know the game or Windows.** Plinth only counts its own taps: if full screen is
  turned off with the keyboard, or by the program itself, the button still says
  `Exit full screen`. Each tap still sends F11 and switches the button, so from then on it says
  the opposite of what the screen does, until full screen changes once more outside Plinth or the
  template is loaded again, which starts it `off`.
- **It needs a tap and is never read:**
  `` `mode` shows `self.toggle` and has no tap to switch it `` and
  `` `mode` gives `every_ms` to `self.toggle`, which changes on a tap ``.

**The lock and the mouse button** take it too. The button of the lock (`app.toggle_lock`) and the
one that keeps the mouse off the panel (`app.toggle_mouse_guard`) can have another look while they are on, on a page and in the sidebar:

```yaml
- id: lock
  position: { row: 0, col: 0 }
  action: "app.toggle_lock"
  label: { en: "Lock", es: "Bloquear" }
  icon: "lucide:lock-open"
  tone: info
  show:
    source: self.toggle
    states:
      - value: on
        icon: "lucide:lock"
        tone: warning
```

- **Their taps are not counted.** `on` is while the panel is locked, or while the mouse is kept off
  it, however that came to be: with this button, with another one or in Plinth settings.
- **What the state does not say is the button's**, its colours too. Its `style` and its `tone` are
  written with the same tokens as any other, and go on what is on. While it is on, the background
  does not change as it is touched, so `color.button.background.pressed` does nothing there.
- **Without `show`, what is on has the look of the theme**, its `.toggled` colours
  ([Theming a template](#per-button-style)). Of the button's own colours it keeps the
  border and the shadow.
- **A state changes how it looks, never what it does.** One with `keys`, `action` or `steps` is
  refused:
  `` `lock` has a state with a tap of its own; its tap is always the same (state 1) ``. So is any
  other `source`: `` `lock` cannot `show` a source: its tap is a panel action ``.
- **Make on and off easy to tell apart**, with another image or another icon and not by the colour
  alone. A screen reader says which one it is by itself.

### `widget`

A button can show a widget: a drawing that moves with what it reads, its value and the button's name.
A template asks for one of those Plinth comes with, by its `name`:

```yaml
- id: cpu
  position: { row: 0, col: 0 }
  label: "CPU"
  keys: "ctrl+shift+esc"
  widget: { name: performance-meter }

- id: ram
  position: { row: 0, col: 1 }
  label: { en: "Memory", es: "Memoria" }
  long_press: { keys: "ctrl+shift+esc" }
  widget:
    name: performance-meter
    look: radar
    params: { measure: memory }
    hide_value: true
```

- **`performance-meter`** is the load of the CPU, or the memory in use. Its radar goes round
  once every four seconds, in fifteen steps each second, and has a dot for each 10 % it reaches. At its warning the dot of that ten
  turns red: 70 % for the CPU and 85 % for the memory. At its alarm, 80 % and 95 %, all of it turns red,
  and so does the key. It is read every two seconds, while it is on screen.
- **`look`** says which of its drawings: `radar`, which it has when nothing is written; `gauge`, an arc that
  fills; or `bar`. The last two have a thin line at the warning and another at the alarm, and with them the
  key takes the colours of the tone `warning` at the warning.
- **`params`** are its settings in this button, each a whole number, `true` or `false`, or one of its
  options. `performance-meter` takes `measure`: `cpu`, which it has when nothing is written, or
  `memory`; and `unit`, for the number of the memory: `percent`, or `gb`. The drawing and the limits are in
  percent with both. Anything else is refused:
  `` `cpu` gives its widget a `measure` that is not a whole number, `true`, `false` or an option ``.
- **`hide_value`**, when `true`, leaves the drawing and the name, without the number.
- **A `look` or a setting the widget does not have is as the widget comes**, and a widget Plinth does
  not have leaves the button with its name and an en dash (`–`), as a value that cannot be read does.
  The template loads all the same, and what the button does goes on working.
- **The button does what it says**, as any other. A widget brings no action of its own, and nothing it
  reads ever fires one. It can have a `long_press` or a `double_tap` without a tap, or nothing at all.
- **Its colours are those of the theme**, with the button's `tone` and `style` over them, in the drawing
  too. In the alarm the key takes the colours of the tone `danger`, whatever the button says. Its
  `image` goes under the drawing, and goes away while the key is red, which it would hide.
- **It takes no `show`, `sublabel` or `icon`**: `` `cpu` has a `widget`, which does not allow `show` ``. Nor
  does it go in the sidebar: `` `cpu` is in the sidebar, which does not allow `widget` ``.
- **Its colours, its pictures, its speed and its limits can be those of the template**: see
  [What a template changes of a widget](#what-a-template-changes-of-a-widget).

### What a template changes of a widget

A template in a folder can have its own colours, pictures, speed and limits for a widget. They are for all
of its buttons with that widget, and for no other template. It says them in `widgets/<name>/widget.yaml`, `name`
being that of the widget, with the pictures beside it:

```text
my-mage\
  template.yaml
  widgets\
    performance-meter\
      widget.yaml
      glass.webp
      glass-amber.webp
      glass-red.webp
```

```yaml
version: 1
settings: { cpu_warn: 75, cpu_alarm: 90 }
looks:
  radar:
    signal: "#7dffa0"
    mark: "#ff7a5c"
    signal_alarm: "#ffb0a0"
    key_alarm: "#5e1409"
    text_alarm: "#ffe0d0"
    turn: "2.5s"
  gauge:
    glass: "glass.webp"
    glass_warn: "glass-amber.webp"
    glass_alarm: "glass-red.webp"
```

Everything but `version` can be left out, and what is left out is as the widget comes. `looks` has the
drawings by the name the `look` of a button has, and each one its parts. Those of `performance-meter`:

| Part | In | What it is |
|---|---|---|
| `signal` | `radar` | its rings, what goes round and its dots |
| `signal_alarm` | `radar` | all of that, in the alarm |
| `mark` | `radar` | the dot of the warning |
| `turn` | `radar` | how long it takes to go round, from 1 to 20 seconds |
| `fill` | `gauge`, `bar` | what fills, and the track under it |
| `fill_warn`, `fill_alarm` | `gauge`, `bar` | the same, in the warning and in the alarm |
| `key_warn`, `text_warn`, `border_warn` | `gauge`, `bar` | the key, its texts and its edge, in the warning |
| `key_alarm`, `text_alarm`, `border_alarm` | `radar`, `gauge`, `bar` | the same, in the alarm |
| `glass` | `radar`, `gauge`, `bar` | a picture under the drawing |
| `glass_warn` | `gauge`, `bar` | the one of the warning |
| `glass_alarm` | `radar`, `gauge`, `bar` | the one of the alarm |

- **`settings`** are its limits, in percent: `cpu_warn` and `memory_warn`, from 10 to 99, and `cpu_alarm` and
  `memory_alarm`, from 11 to 100. A warning goes under its alarm: one that does not is lowered until it does.
- **A colour** is `"#rrggbb"` or `"#rrggbbaa"`, in quotes: without them YAML takes it for a comment. It is
  painted as it is written, and never goes lighter or darker by itself.
- **A time** is `"4s"`, `"2.5s"` or `"2500ms"`. A turn takes that to the nearest of its steps, which are fifteen each second,
  and ten with **Balanced**.
- **A picture** is a path from the folder of `widget.yaml`, with the rules of any other [path](#paths). It is an
  image like those of the template: it has the limits of the `image` of a button, and counts towards
  the 64 files and the 16 MiB, after all the others.
- **`glass` goes in the place of the `image` of the button.** Where the level changes the key, which is the
  alarm in all of them and the warning in `gauge` and `bar`, neither is there, since it would hide the colour: only
  the one of that level, `glass_warn` or `glass_alarm`. Without it, the key has its colour alone. The warning of `radar`
  does not change its key, so it has no `glass_warn`.

**Plinth settings** change all of it but `settings`, in the **Widget** tab of a button: see
Buttons. They write only what changes, and the rest of the file stays as it is, with its
comments. A file that says nothing any more is taken away, unless it has a comment. One that uses the YAML
signs `&` and `*`, that is not `version: 1` or that cannot be read is only changed by hand, and so are all of them in
a template with more than 1 MiB of those files, or more than 1024.

The file has 64 KB at most, and is read with the template, when it goes on the panel. Only the folders of the
widgets its buttons ask for are read, 16 at most, and never through a link.

**Nothing wrong in it stops the template from loading**, nor changes what its buttons do. What is wrong is as
the widget comes, the rest of the file is used, and **Plinth settings** says what and where under
**Template check**, such as `performance-meter: radar has no “sinal”`. It says too which colours are not
told from their key, at 3:1 for the drawing and 4.5:1 for the texts, and which ones are over a picture, where
that cannot be measured.

### `style`

A page button can change its own eight colours over the template's `theme`:

```yaml
style:
  color.button.background.rest: "#7a1f2b"
  color.button.text.rest: "#ffffff"
  color.button.border: "#d08770"
  color.button.background.pressed: "#9a2f3b"
  color.button.icon.rest: "#f2c14e"
  color.button.halo.rest: "#f2c14e80"
  color.button.shadow: "#00000073"
  color.button.chip.background.rest: "#f2c14e33"
```

Only those eight tokens, from one to eight of them, each checked like in `theme`. Every other
token keeps the theme. `color.button.halo.rest` is a glow around the button and
`color.button.shadow` the shadow it casts, both transparent unless something gives them a
colour ([The halo and the shadow of a button](#the-halo-and-the-shadow-of-a-button)).
`color.button.chip.background.rest` is a circle behind the button's `icon`,
transparent too, and only seen on a button with an icon; its icon needs 3:1 against it
([The chip behind the icon](#the-chip-behind-the-icon)).
`color.button.icon.rest` paints an [icon Plinth brings](#icons-plinth-brings);
a `style` that changes the text and not the icon changes the icon too, so
`style: { color.button.text.rest: "#ffffff" }` gives a white label and a white icon. The rules
and messages are in [Theming a template](#per-button-style).

A background, a border, the halo, the shadow or the chip may be translucent, `#rrggbbaa`, so a page's
background picture shows through the key: `style: { color.button.background.rest: "#262a3b80" }`
is the default key at half its opacity. The text must stay opaque; the colours that may be
translucent are in [Transparency](#transparency).

### Tones

A page button can ask for a colour function with `tone`, and the theme decides its colours:

```yaml
- { id: eject, position: { row: 0, col: 0 }, keys: "ctrl+e", label: "Eject", tone: danger }
- { id: team_a, position: { row: 0, col: 1 }, keys: "1", label: "Team A", tone: group-1 }
```

- There are twelve. Six are of state, and keep their family of colour in every theme:
  `accent`, `danger`, `warning`, `success`, `info` and `muted`. The other six are groups, for
  buttons that belong together: `group-1` to `group-6`.
- A tone gives the button seven colours: its background at rest and pressed, its text, its
  border, the colour of an icon Plinth brings, its halo and the chip behind its icon, the
  theme's `color.tone.<tone>.*` tokens. It gives no shadow: that stays the theme's or the
  `style`'s. A tone's halo and chip replace the theme's, so in a theme that gives its tones no
  halo or no chip a key with a tone has none.
  Any other name is refused by the schema, which lists the tones.
- **The order**: the theme, then the tone, then the button's `style`, then the `style` of the
  face shown. A `style` changes only the colours it gives, so
  `tone: danger` with `style: { color.button.text.rest: "#ffffff" }` keeps the tone's background and
  border with white text, and a white icon: the icon follows the text of the `style` unless the
  `style` gives `color.button.icon.rest` too.
- **A face** of [`show`](#show) can have its own `tone`, which replaces the button's while it
  is shown; a face without one keeps the button's.
- **On any button**, like `style`: on a page, in the sidebar, and on the
  [quit button](#the-quit-button), whose red it replaces.
- A template cannot change the colours of a tone with `theme`; only a theme of Plinth does. See
  [Theming a template](#the-tokens).

### `disabled_when_locked`

While the lock (`app.toggle_lock`) is on, some buttons stop working, so a tap in the middle of a
fight cannot change page or close the panel. Each button can say whether it is one of them:

```yaml
- { id: fireball, position: { row: 0, col: 0 }, keys: "1", label: "Fireball", disabled_when_locked: true }
- { id: next, position: { row: 1, col: 0 }, action: "app.next_page", label: "More", disabled_when_locked: false }
```

- `true`: while the panel is locked, the button sends nothing, does nothing and shows dimmed.
- `false`: the button works whether the panel is locked or not.
- Absent: it depends on the action, so a template that does not say behaves as the lock always
  has:

  | action | while the panel is locked, by default |
  |---|---|
  | `app.next_page`, `app.prev_page`, `app.go_to_page`, `app.open_folder`, `app.back`, `app.home` | blocked |
  | `steps` with one of those six among its steps | blocked |
  | `app.quit` | blocked |
  | `app.launch:<name>` | blocked |
  | `keys`, `hold`, `loop`, `repeat`, any other `steps`, a game action, `app.switch_sidebar`, `app.toggle_mouse_guard` | works |
  | `app.toggle_lock` | always works |

- The lock itself always works, so the panel can always be unlocked: `disabled_when_locked: true`
  on an `app.toggle_lock` button is refused:
  `` `lock` toggles the lock, so it cannot be disabled when locked ``. `false` is accepted.
- It goes on any button: on a page, on a folder's page, in the sidebar, and on the quit button.
- A key that works while the panel is locked still does not close its folder: see
  [`after_press`](#folders).
- The swipe is not a button: whether the lock stops it is said once, at the top level. See
  [The swipe and the lock](#the-swipe-and-the-lock).

### `block_other_presses`

A press runs until its last key is sent: a few milliseconds for a key, up to 3 seconds for
`steps` with holds and waits. Each button says what happens to a tap made while a press on it
runs:

```yaml
- { id: fireball, position: { row: 0, col: 0 }, keys: "1", label: "Fireball" }
- id: queue
  position: { row: 0, col: 1 }
  label: "Queue"
  block_other_presses: false
  steps:
    - keys: "1"
    - wait_ms: 1500
    - keys: "2"
```

- `true`, or absent: while a press on this button runs, a tap on any button, this one too, is
  dropped. It sends nothing, then or later, and the panel stays as it was. A second tap on the
  same button does not run its steps again.
- `false`: a tap made while a press on this button runs waits, and runs as soon as this press
  ends. In the example, a tap on `Fireball` during `Queue`'s wait sends its `1` after `Queue`'s
  `2`.
- What counts is the button whose press is running, not the one tapped meanwhile: a tap on
  `Queue` while `Fireball`'s press runs is dropped.
- It goes on any button: on a page, on a folder's page, in the sidebar, and on the quit button.
- A swipe is not a press: one made while a press runs waits and moves the page once it ends.

## The sidebar

```yaml
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: switch_side, position: { row: 1, col: 0 }, action: "app.switch_sidebar", label: "Switch side" }
    - { id: quit, position: { row: 2, col: 0 }, action: "app.quit", label: "Quit" }
```

- `default_side` is `left` or `right`, where the sidebar starts the very first time Plinth
  starts. After that the side saved last decides, for every template: the one chosen under
  **Sidebar side** in Plinth settings or with a button with `app.switch_sidebar`, which change
  the same choice.
- The sidebar of Plinth's own templates has `Mouse` (`app.toggle_mouse_guard`) next to `Lock` and
  `Quit`, and no button to switch side: they leave the side to Plinth settings. A template of
  yours can still have a button with `app.switch_sidebar`, as in the example.
- `components` are buttons like a page's, in a single column (it can be empty). With the default
  sizes it holds up to 5, below the indicator strip (`2·8 + 24 + 5·(44 + 8) = 300`; six need
  352), or without it (`2·8 + 5·44 + 4·8 = 268`; six need 320). They stay on screen whatever the
  page.
- A template with more than one page or with a folder has, at the top of the sidebar, a 24px
  strip that shows where you are: one dot per page of the deck on screen, the current one
  highlighted, or a counter like `3/12` when the dots do not fit; inside a folder, its trail. On
  a page alone in its deck it is empty. It only informs: it does not respond to touch. Its
  height is the fixed token `size.sidebar-indicator.height`, which the fit check reserves. A
  template of one page and no folder has nothing to show there, so it has no strip: the buttons
  start right below the sidebar's padding and the fit check reserves nothing for it. Whether there is a
  strip is decided on the template as written, not on the buttons your launchers leave on
  screen, so it is the same on every machine.
- A sidebar button may have all that makes the look of a page button, its `label`, `icon`,
  `image`, `hide_label`, `style` and `tone`, but **not `sublabel`, `row_span` or `col_span`**,
  not even a span of 1: `` `lock` is in the sidebar, which does not allow `sublabel` ``. The
  buttons share the height of the column, so all of them are of one size.

### The quit button

A button with `action: app.quit` starts red, with no halo and no shadow: its colours are the
fixed `color.quit.*` tokens, at rest and pressed, and its border is the theme's. Its look can
be changed as that of any other button, on a page or in the sidebar: a `tone` replaces the red,
and a `style` goes over both. It takes an `icon`, an `image` and `hide_label` too, and on a page a
`sublabel`:

```yaml
- { id: quit, position: { row: 2, col: 0 }, action: "app.quit", icon: "lucide:door-open", hide_label: true, style: { color.button.background.rest: "#1d2b3a" } }
```

Without a `label`, or with one that is blank, it is called `Quit` in the language of Plinth, and
a screen reader says so when the name is hidden.

What keeps Plinth from closing by accident is the question, not the look. The panel always asks
"Quit Plinth?" before it closes; `Cancel` or a touch outside keeps it open. The button that
closes it, in that question, is always red. `Quit` in the tray menu closes at once.

### Where each field can be used

| field | page button | sidebar button | quit button |
|---|---|---|---|
| `label` | yes | yes | yes |
| `sublabel` | yes | no | on a page, yes |
| `languages` | yes | yes | yes |
| `icon` | yes | yes | yes |
| `hide_label` | yes | yes | yes |
| `image` | yes | yes | yes |
| `style` | yes | yes | yes |
| `tone` | yes | yes | yes |
| `row_span`, `col_span` | yes | no | on a page, yes |
| `disabled_when_locked` | yes | yes | yes |
| `block_other_presses` | yes | yes | yes |
| `hold` | yes | yes | no |
| `loop` | yes | yes | no |
| `repeat` | yes | yes | no |
| `stop_on_key` | yes | yes | no |
| `long_press` | yes | yes | no |
| `double_tap` | yes | yes | no |
| `show` | yes | yes | no |
| `widget` | yes | no | on a page, yes |

`disabled_when_locked` is never `true` on the lock button (`app.toggle_lock`), and the lock
button takes no `long_press` or `double_tap` either. Neither does the mouse button
(`app.toggle_mouse_guard`), which goes on any button that takes a panel action and which
`disabled_when_locked: true` stops while the panel is locked. Of `show`, both take only
[`self.toggle`](#a-button-of-two-states).

## Folders

A folder is a deck of pages like `pages`, with an `id`, that opens over the page it is opened from.
Folders open inside folders, too.

```yaml
pages:
  - id: travel
    components:
      - { id: open_tools, position: { row: 1, col: 1 }, action: "app.open_folder:tools", label: "Tools" }
folders:
  - id: tools
    name: "Tools"
    after_press: stay
    pages:
      - id: main
        components:
          - { id: tools_back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
          - { id: hammer, position: { row: 0, col: 1 }, keys: "h", label: "Hammer" }
      - id: more
        components:
          - { id: tools_home, position: { row: 0, col: 0 }, action: "app.home", label: "Home" }
          - { id: anvil, position: { row: 0, col: 1 }, keys: "j", label: "Anvil" }
```

| field | required | what it is |
|---|---|---|
| `id` | yes | the folder's name, which `app.open_folder:<id>` points to |
| `name` | no | its name for people, which the sidebar's strip shows while it is open, with its [languages](#languages) beside it if it has them; without one, the strip shows its `id` |
| `after_press` | no | what the folder does after one of its keys is sent |
| `pages` | yes | its pages, at least one, written like those of `pages`; it opens on the first |

- `id` follows the rules of a page `id`:
  `` `Raid` is not a valid folder id: it must start with a lower-case letter ``. No two folders
  share an `id`: `` duplicate folder identifier: `raid` ``.
- `name` follows the rules of a page `name`:
  `` folder `raid` has an invalid name: it holds a line break ``.
- A folder's pages follow every rule of a page: their `id`s are unique within the folder (a
  folder may have a `main` like `pages`), their button `id`s unique in the whole template, and they
  may have their own `background`.
- Three actions move through the folders: `app.open_folder:<id>` opens one, `app.back` closes the
  one on top, and `app.home` closes them all. Opening a folder that is already open goes back to
  it.
- Swiping moves through the folder's pages, and **swiping back on its first page closes it**.
- **Every folder must be reachable:** an `app.open_folder:<id>`, a button's `action` or one of its
  [`steps`](#steps), opens it from a page of `pages`, from the sidebar, or from a folder that is
  reachable itself. A folder that only opens from folders nothing reaches does not count. The first one that cannot be reached, in the order the
  folders are written, is reported:
  `` folder `raid` cannot be reached from the pages or the sidebar ``.
- **Every page of a folder must have a way back on screen:** a button with `app.back`, `app.home`
  or `app.go_to_page`, as its `action` or one of its `steps`, on that page or in the sidebar. Swiping back does not count, so a folder of
  pages with no such button is refused:
  `` page p0 of folder raid has no way back: put `app.back`, `app.home` or `app.go_to_page` on it or in the sidebar ``.
- `after_press` is what the folder does after a button of its pages sends its keys:

  | value | what it does |
  |---|---|
  | `close` (default) | the folder closes, back to where it was opened from |
  | `home` | every folder closes, back to the page of `pages` |
  | `stay` | the folder stays open |

  A button of the panel's own (`app.*`), one with an `app.*` among its `steps`, or one of the
  sidebar does not count, and nothing moves while the panel is locked or if the keys could not be
  sent.

The way back can be in the sidebar instead, so the folder pages keep every cell for keys. Here the
page `world` opens `raid`, which closes after a key and opens `marks`, two pages that go back home
after a key:

```yaml
pages:
  - id: world
    components:
      - { id: open_raid, position: { row: 0, col: 2 }, action: "app.open_folder:raid", label: "Raid" }
folders:
  - id: raid
    after_press: close
    pages:
      - id: group
        components:
          - { id: group_finder, position: { row: 0, col: 0 }, keys: "i", label: "Group finder" }
          - { id: social, position: { row: 0, col: 1 }, keys: "o", label: "Social" }
          - { id: open_marks, position: { row: 0, col: 2 }, action: "app.open_folder:marks", label: "Targets" }
  - id: marks
    after_press: home
    pages:
      - id: party
        components:
          - { id: target_self, position: { row: 0, col: 0 }, keys: "f1", label: "Target self" }
          - { id: target_party_1, position: { row: 0, col: 1 }, keys: "f2", label: "Party 1" }
      - id: more
        components:
          - { id: target_party_2, position: { row: 0, col: 0 }, keys: "f3", label: "Party 2" }
          - { id: target_party_3, position: { row: 0, col: 1 }, keys: "f4", label: "Party 3" }
sidebar:
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: switch_side, position: { row: 1, col: 0 }, action: "app.switch_sidebar", label: "Switch side" }
    - { id: back, position: { row: 2, col: 0 }, action: "app.back", label: "Back" }
    - { id: home, position: { row: 3, col: 0 }, action: "app.home", label: "Home" }
    - { id: quit, position: { row: 4, col: 0 }, action: "app.quit", label: "Quit" }
```

Five buttons is as many as the sidebar holds below its indicator strip in the 900×300 window
with the default theme, with no room to spare: a theme that raises `size.sidebar.gap` or
`size.sidebar.padding` fits four. This example has the strip, as it has several pages and a
folder; a template of one page and no folder has none, and its five buttons need 268px.

## Launchers

A button can open an application or a link, such as Discord, Steam or the browser, with
`action: "app.launch:<name>"`. The template only names the launcher: what each name opens is
yours, in `launchers.json`, or Plinth's own list when there is no file, so a template you import
can never run anything of its own.

```yaml
- { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
```

`launchers.json` sits next to `prefs.json`, in the `plinth` folder of your configuration folder
(`%APPDATA%\plinth\` on Windows). Plinth reads it when it starts and when you pick
`Reload templates` in the tray. It writes it only when you import a Stream Deck profile whose
keys open links or programs, and only with **Import**: each one is added after what the file has
(see Importing a Stream Deck profile). It is UTF-8, with or
without the byte-order mark Windows PowerShell 5 puts at the start:

```json
{
  "launchers": [
    { "name": "notes", "target": "notepad.exe", "args": ["todo.txt"] },
    { "name": "discord", "target": "discord://" },
    { "name": "browser", "target": "https://www.example.com", "show": false }
  ]
}
```

| field | required | what it is |
|---|---|---|
| `name` | yes | what `app.launch:<name>` points to, with the rules of a launcher name; no two launchers share one |
| `target` | yes | a link, if it starts with a scheme (`discord://`, `spotify:`, `https://…`), or else a program: a path to it or to a shortcut, or a bare name such as `calc.exe`, which Windows looks for |
| `args` | no | what a program gets after its name, quoted where an argument has a space; a link takes none |
| `show` | no | `false` hides the launcher; `true` when absent |

- **What is not there is not shown:** a button whose tap opens a launcher that is not in the
  file, that has `show: false`, or whose application is not installed, is not drawn. On a page
  its cells stay empty: the page keeps its grid. In the sidebar it leaves no gap: the sidebar is
  a list, and the buttons below it move up. A `long_press` or a `double_tap` that opens one is
  not there either, and its button keeps its other gestures, on a page or in the sidebar.
- **Pages and folders left with nothing are not shown either:** a page with no button left
  goes, and the page dots and the swipe skip it (a navigation button, such as `app.next_page`,
  counts as a button). A folder with no page left, or with a page left without a way back
  (`app.back`, `app.home` or `app.go_to_page`, on the page or in the sidebar), goes, and so do
  the buttons that open it. A button whose tap goes to a page that went (`app.go_to_page`, or a
  step of its `steps`) goes too; a `long_press` or a `double_tap` that does, only that gesture.
  Each of these can take something else with it, so Plinth repeats until nothing more goes. The
  panel opens on the first page left. If no page of the root is left, the first one stays, empty,
  with its grid, and the sidebar. When the launchers change, the panel stays where it was, or
  goes back to that first page if the page on screen went, or one a folder open on screen would
  go back to.
- **Installed:** a program given by its path (with a `\` or a `/`) only if the file is there;
  a bare program name such as `calc.exe` always, since Windows looks for it when it opens; an
  `http` or `https` link always; a link with any other scheme (`discord://`) only if an
  application is registered for that scheme, as Windows keeps under
  `HKEY_CLASSES_ROOT\<scheme>` with the value `URL Protocol`. The scheme is read in lower case.
  Off Windows every scheme counts as registered. Plinth checks when it reads `launchers.json`,
  at start and with `Reload templates`: install an application while Plinth is open and pick
  `Reload templates` to see its button.
- **A file with an error shows none:** broken JSON, a field the format does not have, a name
  written twice or not valid, or an empty `target` and no launcher is shown. The panel says why
  on a card, `launchers.json` did not load, when Plinth starts and when you pick
  `Reload templates`; mend the file and reload. Plinth does not fall back on its own list then:
  it would not be what your file says.
- **Without the file, Plinth's own list:** these launchers, in this order, each shown if it is
  installed. The folders `apps` and `games` of `desktop/` use them. A `launchers.json` replaces the
  whole list: copy the ones you want to keep into it.

  | name | target |
  |---|---|
  | `browser` | `https://www.google.com` |
  | `explorer` | `explorer.exe` |
  | `calculator` | `calc.exe` |
  | `discord` | `discord://` |
  | `spotify` | `spotify:` |
  | `steam` | `steam://open/main` |
  | `battlenet` | `battlenet://` |
  | `slack` | `slack://open` |
  | `telegram` | `tg://` |
  | `whatsapp` | `whatsapp:` |
  | `onepassword` | `onepassword:` |
  | `razer` | `razer-synapse:` |
  | `gemini` | `https://gemini.google.com` |
- **Where it can go:** the tap, a `long_press`, a `double_tap` and the sidebar. Not a step, and
  so not a `loop`.
- **What it does:** the application or the link opens and comes to the front, over the game.
  The panel stays where it was. If it does not open, a strip over the bottom of the page says
  which button did not work and why; tap it, or press another button, and it goes away.
- **The lock:** like moving through the pages, it does nothing while the panel is locked, unless
  the button says `disabled_when_locked: false`.
- **The icon:** the button's own `icon` or `image`, as any button.

## Backgrounds

```yaml
background:
  image: "images/stone.png"      # the default of every page
pages:
  - id: spells
    components: [ … ]            # shows stone.png
  - id: travel
    background:
      image: "images/glow.webp"  # this page's own, instead of the default
    components: [ … ]
```

- `background` at the top level is the default background of every page; `background` on a page
  replaces it for that page. A page with neither has none.
- It covers the page behind its buttons (cropped, never stretched) and changes with the page,
  with its `page_transition`.

```yaml
panel_background:
  image: "images/mesh.svg"       # one picture behind the pages and the sidebar
```

- `panel_background`, at the top level only, is one picture behind the whole panel: the page and
  the sidebar alike, so a picture that runs across the panel is not cut where the sidebar starts.
  It covers the panel (cropped, never stretched) and **stays still** when the page changes: only
  the buttons move.
- With a `panel_background` the sidebar paints no colour of its own, and the picture shows behind
  its buttons. Without one, the sidebar keeps its plain colour.
- A template may have both: a page's background, its own or the default, is drawn over the panel
  background, in the page's area.
- It takes the same image as a `background`, with the same [limits](#limits). The colours stay
  under the picture, and [contrast](#contrast) is still measured against them, not
  against the picture.

## Effects

```yaml
effects:
  page_transition: fade
  press: sink
  long_press: pulse
  hold: none
  loop: glow
```

From a closed catalogue, for every page and every button, the sidebar's too:

| field | value | what it does |
|---|---|---|
| `page_transition` | `slide` (default) | the pages slide across |
| | `fade` | the pages fade into each other without moving |
| | `none` | the new page replaces the old one at once |
| `press` | `lighten` (default) | a held button takes `color.button.background.pressed` |
| | `sink` | a held button shrinks a little and keeps its colour |
| | `none` | no visual reaction |
| `long_press` | `fill` (default) | while a button with a [`long_press`](#long_press) is held, a layer of `color.button.background.toggled` at 40 % rises from its bottom, and flashes when the long press fires |
| | `pulse` | only the flash when the long press fires |
| | `none` | no sign of the long press |
| `hold` | `glow` (default) | a button whose [`hold`](#hold) keeps its key down has a fixed border of `color.button.background.toggled` |
| | `none` | no sign of the held key |
| `loop` | `pulse` (default) | a button whose [`loop`](#loop) or [`repeat`](#repeat) runs has a border of `color.button.background.toggled` that beats once a round, every `every_ms` but never more than twice a second |
| | `glow` | the fixed border of a held key |
| | `none` | no sign of the running loop or repeat |

All five are optional, and a missing one is its default. Their durations are the theme's
`motion.page-transition.duration` and `motion.press-feedback.duration`, the template's
[`long_press_ms`](#gestures) and a loop's or a repeat's `every_ms`. A toggle that is on (the lock)
keeps its colours with every press effect. With **Reduce motion**, or the system's when Plinth
follows it, `fill` only flashes, as `pulse`, and a loop's `pulse` stays a fixed border.

## Gestures

```yaml
gestures:
  long_press_ms: 700
  double_tap_ms: 250
```

How long the gestures of every button take, in milliseconds:

| field | default | range | what it is |
|---|---|---|---|
| `long_press_ms` | 400 | 300 to 1500 | how long a button is held before its [`long_press`](#long_press) fires |
| `double_tap_ms` | 300 | 150 to 500 | how soon after a tap a second one makes a [`double_tap`](#double_tap); only a button with one waits it |

Both are optional, and a missing one is its default. A value outside its range is refused:
`` the template does not satisfy the schema at `/gestures/long_press_ms` ``. They hold for every
button of the template, the sidebar's too.

## The swipe and the lock

```yaml
swipe_disabled_when_locked: false
```

- `true`, or absent: while the panel is locked, a swipe does not change page, and the page does
  not even follow the finger. This is what the lock has always done.
- `false`: a swipe changes page whether the panel is locked or not, so a template can lock its
  keys and still be swiped through.

It only decides the swipe. Each button says what the lock does to it with its own
[`disabled_when_locked`](#disabled_when_locked).

### A template with its own lock rules

```yaml
swipe_disabled_when_locked: false
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: switch_side, position: { row: 1, col: 0 }, action: "app.switch_sidebar", label: "Switch side", disabled_when_locked: true }
    - { id: quit, position: { row: 2, col: 0 }, action: "app.quit", label: "Quit" }
    - { id: quiet, position: { row: 3, col: 0 }, keys: "q", label: "Quiet", disabled_when_locked: true }
    - { id: next, position: { row: 4, col: 0 }, action: "app.next_page", label: "Next", disabled_when_locked: false }
```

While this panel is locked:

- a swipe and `Next` still change page;
- `Quiet` is dimmed and sends nothing, and `Switch side` is dimmed and leaves the sidebar where it
  is;
- `Quit` is refused, as by default;
- the buttons that do not say keep their defaults: a key on a page still goes out, and a page
  button such as `app.prev_page` does not move.

`Lock`, which never stops, unlocks it, and every button works again.

## Icons Plinth brings

Plinth brings two collections of icons inside the program: the whole of
[Lucide](https://lucide.dev) 1.84.0, its 2151 icons, and the 4180 icons of
[game-icons.net](https://game-icons.net) in the folder of each author (all but its `badges/`,
which would be full discs). Any template, a single file too, puts one in an `icon` by its name:

```yaml
- { id: fight, position: { row: 0, col: 0 }, keys: "1", label: "Fight", icon: "lucide:swords" }
- { id: bag, position: { row: 0, col: 1 }, keys: "i", label: "Bag", icon: "game:delapouite/backpack" }
```

- **A Lucide name** is `lucide:` and the icon's name on [lucide.dev](https://lucide.dev/icons),
  in lower case: letters, digits and `-` (`lucide:gamepad-2`).
- **A game-icons.net name** is `game:`, the author's folder, `/` and the icon's name, as the
  collection's files are (`lorc/castle.svg` is `game:lorc/castle`): letters, digits and `-`.
  The folder is needed, because some names are in more than one (`game:lorc/castle` and
  `game:delapouite/castle`). Its icons are a white shape on a black square; Plinth draws only
  the shape. They are under CC BY 3.0, credited to each author in `THIRD-PARTY-NOTICES.md`.
- **Only in `icon`**: of a page button, of a sidebar button, and of a face of `show.states`. Not
  in `image`, nor in a `background` or `panel_background`.
- **Its colour is the icon colour**: `color.button.icon.rest`, and `color.button.icon.toggled`
  while a toggle such as the lock is on, from the theme, the button's [tone](#tones), its own
  `style` and the face shown. It follows the text: where the theme, a `style` or a face changes
  `color.button.text.rest` (or the theme `color.button.text.toggled`) and not the icon, the icon
  takes the text's colour, so a template that only recolours the label recolours the icon too.
  It takes the place and the size of an icon from a file. An icon from a file keeps its own
  colours.
- **It counts for no limit**: not for the 64 files nor the 16 MiB of a template, nor for the
  limits of an `icon`. A name used on several buttons is one image.
- Only what starts with `lucide:` or `game:` is a name; anything else is a path, with the
  messages of [Images](#images) (`xyz:map` and `C:x.png` are paths that break the rules).

| problem | message |
|---|---|
| a name Plinth does not have | `` `lucide:mapp` is not an icon Plinth has ``, `` `game:nadie/backpack` is not an icon Plinth has `` |
| a badly written name (empty, upper case, a `/` too many, another character) | `` `lucide:Map` is not an icon name: it is `lucide:<name>` or `game:<folder>/<name>` `` |
| `game:` without its folder | `` `game:backpack` needs its folder, as in `game:delapouite/backpack` `` |
| a name in `image`, in a `background` or in `panel_background` | `` `lucide:map` is an icon of Plinth: it goes in `icon` `` |

## Images

Only a template **in a folder** can reference images: in a single-file template any `image`,
`icon`, `background` or `panel_background` that is a path is refused with
`a single-file template cannot reference images; put it in a folder with template.yaml`. An
`icon` that names an icon Plinth brings is not a path (see
[Icons Plinth brings](#icons-plinth-brings)).

### Formats

**PNG, WebP, JPEG, GIF and SVG, still or animated.** An animated GIF, APNG or WebP plays on
the panel as it is, and so does an animated SVG; nothing is converted. Plinth recognises an
image by its bytes, and the extension has to match them: `.png`, `.webp`, `.jpg` or `.jpeg` for
a JPEG, `.gif` and `.svg`. Refused:

- any other format, and a `.svg` that is not XML or whose root is not `svg`:
  `` `x.svg` is not a svg file ``;
- a file whose bytes are not what its extension says: `` `x.webp` is not a webp file ``,
  `` `x.png` is not a png file `` for a GIF or an SVG named `x.png`;
- a malformed header, or a width or height of 0: `` `x.png` is not supported: zero size ``,
  `` `x.gif` is not supported: truncated ``;
- a JPEG that is not baseline, extended or progressive of 8 bits (lossless, hierarchical,
  arithmetic or 12 bits), which the window may not paint:
  `` `x.jpg` is not supported: unsupported JPEG ``;
- an SVG whose root does not declare `xmlns="http://www.w3.org/2000/svg"`, which the window does
  not paint as an image: `` `x.svg` is not supported: no SVG namespace ``.

Plinth reads the size from the header (a JPEG's first frame header, a GIF's logical screen)
and walks a GIF's blocks to the end: a GIF with more than one image is animated. Loading a
template decodes no pixel; the window does.

**Reduce motion.** With **Reduce motion**, or the system's when Plinth follows it, an animated
image stands still on a button, as an icon and as a background:

- A GIF, APNG or WebP, on its first frame, as the animation shows it. Plinth decodes that frame
  when the template goes on screen and sends it as a PNG of the same size along with the image.
- An SVG, on its first instant, and it stays an SVG, as sharp as it moves. An animation that
  begins later does not show, and one with a negative `begin` or delay is held already on its
  way. Plinth sends that SVG along with the image, and it takes no more to draw than a still one.

The still image does not count towards the 16 MiB of the template. An image that starts empty,
such as an icon that fades in, stands still empty: draw what has to be seen in its first instant.
Some rare ones keep playing, such as an animated image whose frames Plinth cannot read (an APNG
of 16 bits per channel, for one), and an SVG with `animation` or `animation-play-state` as
`!important` in the `style` attribute of an element.

**Moving pictures.** The user chooses in **Plinth settings** how much the images of any template
move: **Quality** plays them as they are, **Performance** leaves them still as **Reduce motion** does, and
**Balanced** shows about ten frames a second of a GIF, an APNG or a WebP that has more than twelve. Plinth
leaves out of the file the frames that nothing needs and gives their time to the ones before them. It does
not compress anything again, so it is as sharp, and the loop lasts the same.

A frame can only be left out if the next one paints over all of it. Most tools save just what changes from
one frame to the next, and then every frame is needed: with **Balanced** that image plays as it is, and so
does an SVG. To save a WebP that can be slowed, write a whole frame every third one, with `img2webp`, which
comes with [libwebp](https://developers.google.com/speed/webp/docs/img2webp):

```sh
img2webp -loop 0 -kmin 2 -kmax 3 -lossy -q 60 -d 67 frame-*.png -o moving.webp
```

`-d 67` is 67 ms a frame, 15 a second. The file is larger than without `-kmin` and `-kmax`, so check it is
within the [limits](#limits).

**A moving background.** An animated image of any of these formats can go behind a page or behind
the whole [panel](#backgrounds), with any theme, but it is drawn all the time the panel is on screen, not
only when a key is pressed. On one computer, with the panel at rest at 120 Hz, the theme
`cristal` with its keys blurring 16px and a test picture of twelve circles, it took of one
processor core:

- a still picture, 3–4 %;
- a WebP or an APNG at 15 fps, 10 %, and the WebP is half the size of the APNG;
- an animated SVG, 20 %.

Two or three points of each are the meter that timed the frames meanwhile. So a WebP at 15 frames
a second is the one to start from. In a template for a game, a background
that moves can also distract you from what you are playing. The folder
[`theme-cristal-motion`](https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference/theme-cristal-motion)
is an example, `cristal` with its lights in motion. It does not come with Plinth: to use it, copy
the folder, with its `template.yaml` and its `bokeh.webp`, to `%APPDATA%\plinth\templates`, pick
`Reload templates` in the tray, and then `theme-cristal-motion` under `My templates`.

A whole template that moves is
[`niebla`](https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference/niebla),
«Niebla», for the game Enshrouded: a WebP of mist at 15 frames a second behind the panel, another of a
bonfire on one key, that key's `steps` with a wait and a held key, and a clock. It is an unofficial fan
template, not affiliated with Keen Games, and does not come with Plinth: copy its folder, with its
`template.yaml` and its `images`, to `%APPDATA%\plinth\templates` the same way, and pick `niebla`.

Plinth does not draw the panel, so nothing in it moves or costs, while Windows has the displays
off or its session is locked, or while the panel is minimized; it goes on by itself when you can
see it again. A key that Plinth sends switches the displays on, as one of the keyboard does, so a
loop does not let them stay off. Behind another window the panel is drawn all the same, and so it
is when only the touch screen is switched off with its own button, which Windows does not know of.

**SVG.** The size of an SVG is its root's `width` and `height` when both are numbers, in pixels
with an optional `px` and decimals rounded up (`width="48.5px"` is 49); otherwise the last two
numbers of its `viewBox`, separated by spaces or commas (`viewBox="0 0 24 24"` is 24×24). An SVG
with neither, or sized only in other units (`2em`, `100%`) without a `viewBox`, is refused with
`` `x.svg` is not supported: zero size ``. An `animate`, `animateTransform`, `animateMotion` or
`set` element, or a CSS `@keyframes`, makes it animated.

An SVG can carry scripts and links, so Plinth only ever paints it as an image: an `<img>` or a
CSS background with a `data:image/svg+xml;base64,…` URI, never its markup in the page. In that
mode the window's engine (Chromium's WebView2) runs none of its scripts and loads nothing
outside it: an image, font or stylesheet it links to is not shown. That is the engine's
behaviour, not a check of Plinth.

### Paths

An image path is relative to the template's folder and uses `/`, like `images/fire.png`:

- 1 to 4 parts, each starting with a letter or a digit and holding only letters, digits, `.`,
  `_` and `-`, up to 64 characters;
- no `..`, no drive, no leading `/` or `\`;
- it ends in `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` or `.svg`, in lower case;
- no part is a name Windows reserves for a device (`con`, `prn`, `aux`, `nul`, `com1` to `com9`,
  `lpt1` to `lpt9`), in any case and with any extension.

Before reading it, Plinth checks that no part of the path below the template's folder is a
symbolic link or a junction, that it stays inside the folder, and that it is a regular file.

### Limits

| use | largest image | largest file |
|---|---|---|
| `icon` | 256×256 | 256 KiB |
| `image` | 1024×1024 | 1 MiB |
| `background`, `panel_background` | 2048×2048 | 4 MiB |

- **Per template:** at most **64 distinct image files and 16 MiB** between them; `template.yaml`
  does not count. Those of its [widgets](#what-a-template-changes-of-a-widget) do, and are the ones left out if
  there is no room.
- A file used in several places counts once, but has to meet the limits of each use: an image
  that is fine as a background can be too large for an icon.
- The same limits hold for every format, still or animated, SVG included. The width and height
  are read from the image's header (an SVG's root), and the file size counts every frame of an
  animation.

### Messages

| problem | message |
|---|---|
| a path that breaks the rules | `` `images/../x.png` is not a valid image path: `..` is not allowed `` |
| a link, or a path out of the folder | `` `images/x.png` leaves the template folder `` |
| a folder, not a file | `` `images/x.png` is not a regular file `` |
| too large for its use | `` `images/x.png` is too large for an icon: 512x512 > 256x256 `` |
| bytes and extension differ | `` `images/x.png` is not a png file `` |
| malformed | `` `images/x.gif` is not supported: truncated `` |
| an SVG without its namespace | `` `images/x.svg` is not supported: no SVG namespace `` |
| too many or too heavy | `the template's images exceed 64 files or 16 MiB` |

## When a template is refused

A template that breaks any rule shows as `(invalid)` in the tray's `Templates` menu, and the panel
keeps working with another one. Pick it and the panel shows a card, `` `name` did not load ``, with
the message of the first problem found; `Close` dismisses it, and the panel keeps the template it
had. The same card appears if a template that was listed as valid fails when it is picked, and when
Plinth starts if the template you used last does not load, or is gone: Plinth opens its default one
and keeps your choice, so once the file is mended it opens at the next start. A template that is
only too large says nothing at the start while the display it was to fill is not connected. After fixing
it, pick `Reload templates`.

The checks run in this order, and the first problem is the one reported:

1. the YAML itself, and no key written twice;
2. the format version;
3. an unquoted colour in `theme`, which gets a hint to quote it;
4. the shape, against the schema: ``the template does not satisfy the schema at `<where>` `` …;
5. the actions, the keys, the theme, the images and the rules above;
6. whether it fits the panel, at the size it has now.

Low contrast is never a reason to refuse a template. Plinth checks the contrast of the theme's
colours and of every button with a [`tone`](#tones) or a [`style`](#style) of its own, as
[Theming a template](#contrast) describes, and only warns: **Plinth settings** lists each
pair of the template on screen that falls short under **Template check**, one line each, such as
`dim · color.button.text.rest on color.button.background.rest · 1.1:1 (needs 4.5:1)` (the button's
id, or `theme`, the two tokens, the ratio they have and the one they need), or says
`No contrast problems`. What is wrong with what it says of a [widget](#what-a-template-changes-of-a-widget)
is there too. A template picked in the tray is checked as soon as it is on screen. The
settings window and the import window are always drawn with Plinth's `default` theme; a template's
theme is only for the panel, its quit dialog, its error card and its error strip.

# Theming a template

A template can change how the panel looks with an optional `theme` block: it picks a theme of
Plinth's catalog, and may override some of the design tokens in
`design/tokens.json` over it; every token it does not mention keeps the
theme's value. The rest of the template format, field by field, is in
[The template format](#the-template-format). A template without a `theme` looks like the theme
`default`.

The tokens file is the single source of the design: a [DTCG 2025.10](https://www.designtokens.org/tr/2025.10/format/)
file, embedded in the binary. Its `$extensions["dev.plinth"]` entry says whether a template may
change each token (`themeable`), whether a theme may not change it either (`fixed`), and between
which bounds (`min`, `max`). Each theme of the catalog is a delta over those tokens, in
`design/themes/<name>.tokens.json`, embedded too.

## Choosing a theme

`theme` is either the name of a theme of the catalog, or a map with an optional `base` and the
tokens it changes over it:

```yaml
theme: default
```

```yaml
theme:
  base: default
  color.button.background.rest: "#1e1e2e"
```

- **The catalog** has six themes:
  - `default`, the design of `design/tokens.json` as it is;
  - `neon`, for a dark picture behind the panel: nearly black keys at 85 %, so the picture shows
    through, with a 2px border and a radius of 8px. Each tone is a border and an icon in a neon
    colour of its own, with light text, and the label has a black shadow at 70 %. A light
    picture under it lowers the real contrast of the labels, which Plinth cannot measure (see
    [Transparency](#transparency));
  - `mosaico`, a flat mosaic of colour by function: each tone is a key of solid colour, with no
    border, a radius of 20px, and white text and icons. A toggle that is on turns the whole key
    amber;
  - `continuo`, for one picture across the whole panel, a template's
    [`panel_background`](#backgrounds): nearly clear keys, dark at 35 % and lighter
    when pressed, so the picture runs on through them, with a pale 1px border and a radius of
    16px. Each tone is a border and an icon in a pastel colour of its own, with white text, and
    the label has a black shadow at 80 %. As with `neon`, a light picture under it lowers the
    real contrast of the labels, which Plinth cannot measure;
  - `arte`, for keys that are tiles of art, each with a frame as its `image` and an
    [`icon` over it](#label-icon-image-and-hide_label): no border, as the frame is
    the border, and a radius of 4px, on opaque keys of a warm near-black. The icons are gold,
    each tone gives its icon a colour of its own, and the pale gold labels have a black shadow at
    80 %. The same frame on every key is one file of the template, however many keys show it.
  - `cristal`, dark glass over one picture across the whole panel, a template's
    [`panel_background`](#backgrounds): keys of a deep blue at 40 % and lighter when
    pressed, which [blur](#the-backdrop-blur) the picture behind them by 14px, with a soft black
    [drop shadow](#the-halo-and-the-shadow-of-a-button), a white 1px border at 45 % and a radius
    of 16px. The text is white, the [sublabel](#the-sublabel) a pale grey-blue, and the label has a
    black shadow at 60 %. Each tone is a border and an icon in a pastel colour of its own, white
    text, and a [chip](#the-chip-behind-the-icon) of that colour at 22 % behind the icon; no tone
    gives a halo. A toggle that is on turns the key sky blue. As with `continuo`, a light picture
    under it lowers the real contrast of the labels, which Plinth cannot measure, and the keys stop
    blurring while the pages fade into each other. The picture can also
    [move](#formats), at a cost.

  A name outside the catalog is refused by the schema, and the message names every theme:
  ``the template does not satisfy the schema at `/theme`: "paper" is not one of "default", "neon", "mosaico", "continuo", "arte" or "cristal"``.
- **Without `base`**, a map goes over `default`; without `theme`, the template is `default`.
- **The order**: the defaults of `design/tokens.json`, then the theme's delta, then the
  template's tokens, then the [aliases](#roles-and-aliases) that are still aliases take their
  role's value, then each value is checked against its range.
- **What a template wrote is kept**: a template that writes `base: default` keeps it, and one
  that writes no base keeps none, so an editor can write it back as it was.

## Naming

Every token name follows one grammar, Primer's with dots:

```
{category}.[{subject}].[{variant}].{property}.[{variant}].[{state}]
```

- **The category** is one of four: `color`, `size` (every measure: widths, gaps, paddings,
  radii), `font` and `motion`.
- **The state goes last**, after the property: `color.button.background.pressed`, never
  `color.button.pressed-background`. A property with states writes its resting one as `.rest`:
  `color.button.background.rest`, `color.button.text.rest`.
- **Parts in brackets are optional**: `color.panel.background` has a subject and a property,
  `motion.page-transition.duration` a subject and a property, `color.tone.danger.background.rest`
  a subject, a variant, a property and a state.

A test (`every_token_follows_the_grammar`) checks every token of the catalog against these
rules.

### Renamed tokens

The tokens took these names when the grammar arrived. A template that still writes an old
name is refused with ``unknown theme token `…` ``; the value of each token did not change.

| before | now |
|---|---|
| `color.button.background` | `color.button.background.rest` |
| `color.button.pressed-background` | `color.button.background.pressed` |
| `color.button.toggled-background` | `color.button.background.toggled` |
| `color.button.text` | `color.button.text.rest` |
| `color.button.toggled-text` | `color.button.text.toggled` |
| `size.sidebar.indicator` | `size.sidebar-indicator.height` |
| `size.touch.min` | `size.touch-target.min` |
| `radius.button` | `size.button.radius` |
| `space.page.padding`, `space.page.gap` | `size.page.padding`, `size.page.gap` |
| `space.sidebar.padding`, `space.sidebar.gap` | `size.sidebar.padding`, `size.sidebar.gap` |
| `font.size.label`, `font.weight.label`, `font.line-height.label`, `font.family.label` | `font.label.size`, `font.label.weight`, `font.label.line-height`, `font.label.family` |
| `motion.page-transition` | `motion.page-transition.duration` |
| `motion.press-feedback` | `motion.press-feedback.duration` |

### Roles and aliases

Seven **roles** name what a design is made of, six colours and one size, and a template may
change them like any other token:

- `color.surface.base`, `color.surface.raised` and `color.surface.accent`;
- `color.text.default` and `color.text.on-accent`;
- `color.border.default`;
- `size.panel.padding`, the space between the edge of the panel and its buttons, in the page and
  in the sidebar: 8px, from 0px to 24px.

In `default`, eleven **component tokens** are aliases of a role: they take its value, so changing
the role changes them all.

| component token | alias of |
|---|---|
| `color.panel.background` | `color.surface.base` |
| `color.sidebar.background` | `color.surface.raised` |
| `color.button.background.toggled` | `color.surface.accent` |
| `color.button.text.rest` | `color.text.default` |
| `color.button.icon.rest` | `color.text.default` |
| `color.button.text.toggled` | `color.text.on-accent` |
| `color.button.icon.toggled` | `color.text.on-accent` |
| `color.button.secondary.text.toggled` | `color.text.on-accent` |
| `color.button.border` | `color.border.default` |
| `size.page.padding` | `size.panel.padding` |
| `size.sidebar.padding` | `size.panel.padding` |

- **A role reaches its aliases.** `theme: { color.text.default: "#ffffff" }` gives every
  button's label `#ffffff`: `--plinth-color-button-text-rest: #ffffff`. In the same way
  `theme: { size.panel.padding: "16px" }` moves both margins, the page's and the sidebar's, to
  16px; a template that wants them apart writes `size.page.padding` or `size.sidebar.padding`.
- **A component token written by the template wins.** `theme: { color.button.text.rest: "#eeeeee" }`
  changes the label and leaves `color.text.default` as it was. Only the aliases a template
  leaves alone follow their role.
- **Aliases live only in the catalog**, in `design/tokens.json` and in the themes'
  `design/themes/*.tokens.json`, written the DTCG way: `"$value": "{color.surface.base}"`.
  Each one names a token with a value of its own type: never an alias of an alias, never a
  cycle. The catalog that breaks that rule does not load. Rust resolves them, so the UI only
  ever sees values.

### The icon follows the text

An [icon Plinth brings](#icons-plinth-brings) is painted in
`color.button.icon.rest`, and in `color.button.icon.toggled` on a toggle that is on. An icon from
a file keeps its own colours.

The icon follows the text of its layer. Each layer is resolved on its own, in this order: the
theme of the catalog, the template's `theme`, the button's [tone](#tones), its
[`style`](#per-button-style) and the `style` of the face shown. A layer that gives
`color.button.text.rest` and not `color.button.icon.rest` gives the icon the text's colour too,
and the same with `.toggled`, which only a theme writes:

- `theme: { color.button.text.rest: "#eeeeee" }` paints the label and the icon `#eeeeee`.
- `style: { color.button.text.rest: "#ff0000" }` paints that button's label and icon red;
  with `color.button.icon.rest: "#0000ff"` as well, the icon is blue.
- A tone always gives its own icon, `color.tone.<tone>.icon`; in `default` it is the tone's
  text colour. A `style` over the tone that changes the text changes the icon too, unless it
  writes its own.

The [sublabel](#the-sublabel) follows the text the same way, in each layer:
`color.button.secondary.text.rest` takes the value of `color.button.text.rest` where a layer
gives the text and not it, and the same with `.toggled`. A tone has no sublabel colour of its
own, so on a key with a tone the sublabel is the tone's text, and a `style` that changes the
text changes the sublabel too.

### The sublabel

The [`sublabel`](#sublabel) of a page button, the smaller line under its label, has
three tokens:

| token | `default` | what it is |
|---|---|---|
| `font.sublabel.size` | 12px, from 8px to 24px | its size, on one line cut with an ellipsis |
| `color.button.secondary.text.rest` | `#a9b0c3` | its colour at rest and pressed |
| `color.button.secondary.text.toggled` | `color.text.on-accent` | its colour on a toggle that is on |

- **With Fill screen it grows** with the button, from `font.sublabel.size` up to 30px, as the
  label grows from `font.label.size` up to 48px. Only the values keep it smaller than the
  label, 12px against 16px by default: the ranges do not enforce it.
- **It takes the label's weight, line height and shadow**: `font.label.weight`,
  `font.label.line-height` and [`color.label.shadow`](#the-label-shadow).
- **Its colour follows the text** of each layer ([above](#the-icon-follows-the-text)), and only
  `color.button.text.rest` and `.toggled`: `color.button.secondary.text.rest` is not an alias
  of `color.text.default`, so a theme that changes that role keeps the sublabel at its own
  colour.
- **It is text**: opaque, and measured at 4.5:1 against the backgrounds of its state
  ([Contrast](#contrast)). A `style` does not take it: it gives the text, and the sublabel
  follows.

### The label shadow

`color.label.shadow` puts a shadow under every button's label and under its icon, whether the
icon comes from a file or is [one Plinth brings](#icons-plinth-brings). It is
transparent in `default`, `#00000000`, so there is no shadow until a theme or a template's
`theme` gives it a colour: `theme: { color.label.shadow: "#000000b3" }` is black at 70 %.

- **The shape is fixed**: 1px down, blurred over 3px. Only the colour is a token, and it may be
  [translucent](#transparency).
- **Only in `theme`.** A button's `style` and its faces cannot change it.
- **It moves nothing.** The shadow is painted around the label and the icon, and neither one
  changes place or size.
- **It is not measured.** [Contrast](#contrast) is measured without it: a shadow helps a label
  read on a photo, but the label has to reach its ratio on its own.

### The halo and the shadow of a button

Two more colours of a button are drawn around it, not on it, and both are transparent in
`default`, `#00000000`, so a key looks as before until something gives them a colour:

- **The halo**, `color.button.halo.rest`, is a glow all around the button, with no offset,
  blurred over `size.button.halo` (12px, from 0px to 24px). A toggle that is on, such as the
  lock, takes `color.button.halo.toggled` instead.
- **The shadow**, `color.button.shadow`, is the shadow the button casts: 4px down, blurred over
  12px. Only the colour is a token.
- **Who gives them.** A theme of the catalog and a template's `theme` give both. A button's
  [`style`](#per-button-style) and a face's give `color.button.halo.rest` and
  `color.button.shadow`. A [tone](#tones) gives its own halo,
  `color.tone.<tone>.halo`, and no shadow.
- **A tone's halo covers the theme's.** Like every colour of a tone, a tone's halo replaces the
  theme's on the buttons with that tone, even when the tone's is transparent. A theme that wants
  a halo on every key gives one to each of its tones too; in the themes that give none, a key
  with a tone has no halo, whatever the theme's `color.button.halo.rest` says.
- **Every button.** The buttons of a page and of the sidebar have them. `Quit` starts with neither,
  whatever the theme says, and takes those of its own `tone` and `style`.
- **They take no room.** Both are painted outside the button and move nothing.
- **The page clips them past its padding.** On the keys at the edge of a page, a halo wider than
  `size.page.padding` (8px by default, under the default 12px halo) is cut. Between keys a halo
  reaches into the gap, and a key drawn later covers the halo of the one before it, while its
  own halo tints the earlier one.
- **They are not measured.** [Contrast](#contrast) is measured without them, like the label's
  shadow.

### The chip behind the icon

`color.button.chip.background.rest` paints a chip behind a button's icon: a circle 140 % of the
icon's box, centred on it, under the icon. A toggle that is on, such as the lock, takes
`color.button.chip.background.toggled` instead. Both are transparent in `default`,
`#00000000`, so there is no chip until something gives it a colour:
`theme: { color.button.chip.background.rest: "#7fe6a838" }` puts a faint green disc behind
every icon.

- **Only behind an icon.** A button with an icon, from a file or
  [one Plinth brings](#icons-plinth-brings), has the chip; a button without one has
  none, whatever the colour says.
- **Who gives it.** A theme of the catalog and a template's `theme` give both. A button's
  [`style`](#per-button-style) and a face's give `color.button.chip.background.rest`. A
  [tone](#tones) gives its own chip, `color.tone.<tone>.chip.background`,
  transparent in every theme of the catalog.
- **A tone's chip covers the theme's.** Like its halo, a tone's chip replaces the theme's on the
  buttons with that tone, even when the tone's is transparent. A theme that wants a chip on
  every key gives one to each of its tones too.
- **Every button with an icon.** The buttons of a page, the buttons that only show a value, and
  the sidebar's have it. `Quit` with an icon starts without one, and takes that of its own `tone`
  and `style`.
- **It may be [translucent](#transparency)**, and usually is: a tint of the key, not a second
  key.
- **It takes no room.** It is drawn under the icon and the label, and moves nothing: a button
  with a chip is laid out as the same button without one. Larger than the icon, it may reach
  under the label next to it.
- **It looks the same in Firefox.** The test suite measures the chip against its icon in
  Chromium, the engine of WebView2. To run the same tests in Firefox, where Playwright's Firefox
  is installed, run, from the repository (it builds the UI first and serves it on port 4173, as
  the end-to-end tests do):

  ```
  pnpm --dir ui exec playwright test -c playwright.firefox.config.ts
  ```

  It is not part of the test suite.
- **It is measured.** The icon needs 3:1 against the chip as it looks: the chip over the key,
  and the key, if translucent, over what is behind it ([Contrast](#contrast)). A
  transparent chip is not measured, since the icon is measured against the key already.

### The backdrop blur

`size.button.backdrop-blur` blurs what is behind a button: the
[panel background](#backgrounds), a page's background or the panel's colour. It is
`0px` in `default`, no blur, and goes from 0px to 24px:
`theme: { color.button.background.rest: "#0b102066", size.button.backdrop-blur: "14px" }` is a
key of dark glass over a picture.

- **Only through a translucent key.** The blur is under the button's background, so it shows only
  where `color.button.background.rest` (or `.pressed`, `.toggled`, or a tone's) is
  [translucent](#transparency). Over an opaque key it changes nothing you can see.
- **Every button.** The buttons of a page and of the sidebar blur what is behind them, `Quit` too:
  behind its red, which is opaque, nothing of it is seen.
- **Only in `theme`.** It is a measure, not a colour: a button's [`style`](#per-button-style) and
  its faces cannot change it.
- **Not while the page changes.** During the change of page the page fades, and the browser
  draws no blur under a button whose page is not fully opaque: for those
  `motion.page-transition.duration` milliseconds the keys show their translucent background over
  the picture as it is, and the blur comes back once the page is still.
- **It is not measured.** [Contrast](#contrast) is measured against the colours, not against the
  blurred picture: a key of glass over a light picture keeps its background dark enough for its
  label on its own.
- **It costs the graphics card.** Every blurred key is drawn again on every frame something moves
  behind it. To measure the cost, run, from the repository (it builds the UI first and serves
  it on port 4173, as the end-to-end tests do):

  ```
  pnpm --dir ui exec playwright test -c playwright.perf.config.ts
  ```

  It is not part of the test suite. In Chromium, the engine of WebView2, it swipes ten times
  back and forth between two pages of 3 × 6 keys of glass over a moving panel background, once
  with the blur at 0px and once at 16px, and writes the 95th percentile of the time between
  frames of each pass:

  ```
  blur 0px: p95 <ms> ms over <frames> frames
  blur 16px: p95 <ms> ms over <frames> frames
  ```

  The bar is a p95 of 20 ms or less with the blur, on the machine the panel runs on. A theme
  whose blur misses it lowers its blur, or sets it to 0px: the cost grows with the radius, so a
  blur that passes at 16px passes at 14px too.

## Writing a theme

Besides `base`, `theme` is a flat map from a token path to a single value:

```yaml
schema_version: "1"
# … metadata, pages and sidebar as usual …
theme:
  color.button.background.rest: "#1e1e2e"   # quoted: an unquoted # starts a YAML comment
  size.button.min: "72px"
  font.label.weight: 700
  font.label.line-height: 1.4
  motion.page-transition.duration: "150ms"
```

The rules:

- **One value per token.** Never a DTCG object (`{ "value": 72, "unit": "px" }`), an alias
  (`{color.surface.base}`) or a CSS expression. Aliases live only in the files of the catalog.
- **Quote every colour.** `color.button.background.rest: #1e1e2e` is read by YAML as a key with no
  value, and the template is rejected with a hint to quote it.
- **Each token once.** A key written twice anywhere in the template, `theme` included, rejects
  the template; YAML would otherwise keep the last one silently.
- **At most 41 tokens**, besides `base`, as many as a template may write, with keys like
  `color.button.background.rest`: lowercase, two to five dot-separated parts.

### Values by type

| type | write | example | rejected |
|---|---|---|---|
| `color` | `#rrggbb`, or `#rrggbbaa` with [transparency](#transparency), quoted (upper or lower case) | `"#1e1e2e"`, `"#1e1e2e80"` | `"#fff"`, `"#1e1e2e8"`, `"rgb(30, 30, 46)"`, unquoted |
| `dimension` | whole pixels, with the unit `px` | `"72px"` | `72`, `"4.5rem"`, `"72.5px"`, `"72 px"` |
| `duration` | whole milliseconds, with the unit `ms` | `"150ms"` | `150`, `"0.15s"` |
| `fontWeight` | a whole number from 1 to 1000, or a DTCG name | `700`, `"bold"` | `"700"`, `"Bold"` |
| `number` | a plain number, at most two decimals | `1.4` | `"1.4"`, `1.234` |

The font weight names are the DTCG ones: `thin`/`hairline` 100, `extra-light`/`ultra-light` 200,
`light` 300, `normal`/`regular`/`book` 400, `medium` 500, `semi-bold`/`demi-bold` 600, `bold`
700, `extra-bold`/`ultra-bold` 800, `black`/`heavy` 900, `extra-black`/`ultra-black` 950. A
name still has to fall inside the token's range.

### Transparency

A colour may carry an alpha byte, `#rrggbbaa`: `00` is fully transparent and `ff` opaque, so
`"#262a3b80"` is the default key at half its opacity, and the panel's background, or a
[background picture](#backgrounds), shows through it. Rust writes a colour back as
`#rrggbb` when it is opaque and as `#rrggbbaa` in lower case when it is not.

- **Backgrounds, borders, halos, shadows and chips may be translucent**:
  `color.button.background.rest`, `.pressed` and `.toggled`, `color.button.border`,
  `color.surface.accent`, `color.border.default`, [`color.button.halo.rest` and `.toggled`, and
  `color.button.shadow`](#the-halo-and-the-shadow-of-a-button),
  [`color.button.chip.background.rest` and `.toggled`](#the-chip-behind-the-icon), and the
  backgrounds, borders, halos and chips of the tones, in `theme`, in a button's
  [`style`](#per-button-style) and in a face's; and [`color.label.shadow`](#the-label-shadow),
  which a template writes only in `theme`.
- **Text and icons must be opaque**: every colour with a `text` or `icon` part in its name, like
  `color.button.text.rest`, `color.button.icon.rest`, `color.text.default`,
  `color.tone.danger.text` or `color.quit.text`.
  A translucent label would blur into the key under it. The template is refused with
  ``invalid theme: theme token `color.button.text.rest` is a text or icon colour and must be opaque, like "#e6e8f0"``.
- **So must the surfaces with nothing under them**: `color.surface.base`,
  `color.surface.raised`, `color.panel.background` and `color.sidebar.background`. The
  message is ``theme token `color.panel.background` is a background with nothing under it and must be opaque, like "#11121a"``.
- **The catalog follows the same rule**: a theme of the catalog that makes a text, icon or
  surface colour translucent does not load.

[Contrast](#contrast) is measured on the colour as it looks: a translucent key over
`color.panel.background`, or in the sidebar over `color.sidebar.background`, and a translucent
border over the background it is measured against. A picture under the panel is not measured: Rust cannot know how light it is, and a
light photo under a key at 85 % lowers the real contrast of its label. A theme meant for photos
keeps its keys nearly opaque, or gives the label a shadow.

Two colours of the panel are not tokens, on purpose: the dashed outline of an empty cell is
`color.button.border` at 40 %, and the strip under the label of a button with an image is the
button's own background at 75 %. Both are derived in `panel.css` from the button's colours, so
they follow its tone and its `style`; as tokens of the theme they would lose that link.

### The six fixed tokens

No template can change these; a theme that mentions one is rejected:

- `color.quit.background`, `color.quit.pressed` and `color.quit.text`: the red `Quit` starts from,
  the same in every theme, and that of the button that closes Plinth in its question, which nothing
  changes. The `Quit` of a template changes with its own
  [`tone` and `style`](#the-quit-button).
- `size.touch-target.min` (44px, WCAG 2.5.5 target size): no sidebar button shrinks below a finger.
- `size.sidebar-indicator.height` (24px): the height of the strip at the top of the sidebar that shows
  where you are. Its text has a fixed size too, half the strip, so a theme cannot push it out.
- `font.label.family`: the panel uses the system font; fonts are not loaded from templates.

### Tokens only a theme changes

The colours of the [tones](#tones), `color.tone.<tone>.background.rest`,
`.background.pressed`, `.text`, `.border`, `.icon`, `.halo` and `.chip.background`, belong to the theme: a theme of the catalog
changes them, and a template's `theme` cannot:
``theme token `color.tone.danger.text` can only be changed by a theme, not by a template``. A
button can still change its own colours with `style`, over its tone.

### The template has to fit the panel

The panel window is 900×300 px. With the theme applied, every page grid and the sidebar must fit
it; a template that does not fit is **rejected, not clipped**.

The page is checked as a grid of **square keys**, all of one size: `key`, the larger of 64px and
the theme's `size.button.min`. So `size.button.min` is a floor: a theme that asks for bigger
buttons keeps them. The same check holds for both layouts, whatever the `Key size` chosen in
**Plinth settings**: with **Fill screen**, the default, the buttons stretch over the page and
`key` is the smallest they get. With **Fixed keys**, the only layout where the `Key size`
(`Small` 64px by default, `Medium` 80px, `Large` 96px) counts, every key is as large as the one
chosen, or the largest smaller one with which the whole template passes these same sums, and
never under `size.button.min`. The sums are:

- page grid height: `rows·key + (rows−1)·size.page.gap + 2·size.page.padding ≤ 300`;
- page grid width: `cols·key + (cols−1)·size.page.gap + 2·size.page.padding ≤ 900 − size.sidebar.width`;
- sidebar height, with `n` buttons: `2·size.sidebar.padding + size.sidebar-indicator.height + n·(size.touch-target.min + size.sidebar.gap) ≤ 300`,
  that is the indicator strip, then a gap and a button for each of the `n`, when the template
  has more than one page or a folder; with one page and no folder there is no strip, and it is
  `2·size.sidebar.padding + n·size.touch-target.min + (n−1)·size.sidebar.gap ≤ 300`;
- sidebar width: `size.sidebar.width − 2·size.sidebar.padding ≥ size.touch-target.min`.

`rows` and `cols` are the largest `row + row_span` and `col + col_span` of the page, where its
farthest button ends, and never less than the page's `grid`, its own or the template's (see
[`position`](#position)), so a `grid` that does not fit is refused the same way.
Solved for the count, the page holds
`⌊(900 − size.sidebar.width − 2·size.page.padding + size.page.gap) / (key + size.page.gap)⌋`
columns and `⌊(300 − 2·size.page.padding + size.page.gap) / (key + size.page.gap)⌋` rows of
keys of side `key`; with **Fixed keys** the panel shows all of them, the ones without a button
as empty slots, and with **Fill screen** only the page's own rows and columns, stretched. With the default
tokens that is 10×4 `Small` keys (`10·64 + 9·8 + 16 = 728 ≤ 772`, and four rows
`4·64 + 3·8 + 16 = 296 ≤ 300`), 8×3 `Medium` keys (`8·80 + 7·8 + 16 = 712`) and 7×2 `Large`
keys (`7·96 + 6·8 + 16 = 736`; three rows need 320).
The sidebar holds up to 5 buttons (`16 + 24 + 5·52 = 300`; six need 352; without the strip,
`16 + 5·44 + 4·8 = 268`, and six need 320). This applies even without a `theme`, and with the
strip five buttons leave no room to spare: a theme that raises `size.sidebar.gap`,
`size.sidebar.padding` or the role `size.panel.padding` above the default fits four. Raising
the role moves the sidebar's margin with the page's, so a template with five buttons and the
strip that raises `size.panel.padding` is refused with the sidebar height message
(`2·size.panel.padding + 284 ≤ 300`, so at most 8px); it can write `size.sidebar.padding: "8px"`
to keep the sidebar as it was.

The layout also sets where a page button's icon goes and how large its text is. With
**Fixed keys** the icon sits above the text at 45 % of the key's side, and the text is
`font.label.size` on one line. With **Fill screen** both grow with the button: the icon up to
160px, above the text, or beside it on a button at least 1.5 times as wide as it is tall, and
the text from `font.label.size` up to 48px, on up to two lines. A [sublabel](#the-sublabel) goes
under the text, `font.sublabel.size` on one line, and with **Fill screen** grows up to 30px.

#### On a phone or a tablet

There the same sums are done with the screen of the device, held each way, in place of 900×300. If the template does
not fit, it is tried smaller, from 100 % down to 75 % one by one, and the first that fits is used. Nothing of the
theme changes but one thing:

- **All of it gets smaller together**: the keys, the text, the gaps, the margins and the borders. At a size of `s` %
  the panel has the screen divided by `s` % to be laid out in, so 412×900 at 80 % is 515×1125.
- **A key never measures less than 48** on the device: 64px, the smallest `key`, at 75 %.
- **A button of the sidebar never measures less than 44**. `size.touch-target.min` is raised as the rest gets smaller,
  so that it comes out at 44: to 55px at 80 %, and to 59px at 75 %.
- **Upright**, with the screen taller than wide, the sidebar is a row and `size.sidebar.width` does not count. With
  `touch` as that raised size, its `n` buttons need `2·size.sidebar.padding + n·touch + (n−1)·size.sidebar.gap ≤ width`.
  The page has the whole width, and the height without the row, which is `2·size.sidebar.padding + touch`, and
  `size.sidebar-indicator.height + size.sidebar.gap` more with the strip. The buttons share the row by what is in
  them.

With the default tokens, five columns fit upright on 360×800 at 97 %, and seven do not fit: they need 512 and at 75 %
there are 480. On 412×900 those seven fit at 80 %.

#### When it does not fit

A template that does not fit shows as `(invalid)` in the tray's `Templates` menu. Picking it
there, or starting Plinth with it as the last one, shows the reason on the panel: the error the
template loader returns, for example the one below. At startup Plinth opens the default template
instead, and says nothing while the display it was chosen for is not connected.

```
the theme does not fit the panel: sidebar height needs 352px but only 300px are available
```

### Error messages

A key or value with the wrong shape (spaces, `;`, braces, parentheses, more than 41 tokens) or
a theme outside the catalog is stopped first by the template schema:
``the template does not satisfy the schema at `/theme/<token>` `` (or `/theme`, `/theme/base`).
Every other problem with the `theme` block starts with `invalid theme: `, then:

| problem | message after the prefix |
|---|---|
| unknown token | `` unknown theme token `color.button.nope` `` |
| fixed token | `` theme token `color.quit.background` is fixed and cannot be changed by a template `` |
| a tone's colour | `` theme token `color.tone.danger.text` can only be changed by a theme, not by a template `` |
| wrong type | `` theme token `size.button.min` expects a dimension in whole pixels, like "64px" `` |
| out of range | `` theme token `size.button.min`: 40px is outside the allowed range 44px to 96px `` |
| a translucent text or icon colour | `` theme token `color.button.text.rest` is a text or icon colour and must be opaque, like "#e6e8f0" `` |
| a translucent surface | `` theme token `color.panel.background` is a background with nothing under it and must be opaque, like "#11121a" `` |
| unquoted colour | `` `color.button.background.rest` has no value; a colour must be quoted, like "#1e1e2e", because an unquoted # starts a YAML comment `` |

## Per-button style

A button on a page can change its own colours with `style`, a map like `theme` that applies
to that button only:

```yaml
pages:
  - id: main
    components:
      - id: big_cooldown
        position: { row: 0, col: 0 }
        keys: "1"
        label: "Cooldown"
        style:
          color.button.background.rest: "#7a1f2b"
          color.button.text.rest: "#ffffff"
```

It takes only these eight tokens:

- `color.button.background.rest`
- `color.button.text.rest`
- `color.button.border`
- `color.button.background.pressed`
- `color.button.icon.rest`
- `color.button.halo.rest`
- `color.button.shadow`
- `color.button.chip.background.rest`

The rules:

- **The same values as `theme`.** Each entry is checked like a theme entry (the token exists,
  it is themeable, the value has its type), and a colour is a quoted `#rrggbb`, or `#rrggbbaa`
  for a translucent background, border, halo, shadow or chip. The messages are
  the theme's, starting with ``invalid style on `<id>`: `` instead of `invalid theme: `.
- **Only those eight.** Any other token, even one a `theme` may change, is rejected:
  ``invalid style on `big_cooldown`: theme token `size.button.min` cannot be set on one button; its `style` only takes …``.
  Sizes, radii and type stay the theme's.
- **One to eight entries.** An empty `style` is rejected by the schema.
- **The icon and the sublabel follow the text.** A `style` that gives `color.button.text.rest`
  and not `color.button.icon.rest` paints the icon in the text's colour too, and the
  [sublabel](#the-sublabel) always
  ([The icon follows the text](#the-icon-follows-the-text)).
- **Only what it gives.** A button's `style` changes only the tokens it names; the rest keep
  the button's [`tone`](#tones), if it has one, or the template's `theme`, and its
  neighbours keep the whole theme. A face's `style` goes over the button's.
- **On the lock and the mouse button, also while they are on**, if they have a
  [state of their own](#a-button-of-two-states): the same eight tokens then go
  on what is on, `color.button.text.rest` in place of the theme's `color.button.text.toggled`, and
  so on. Without one, a button that is on has the theme's `.toggled` colours, whatever its own, and
  only its border and its shadow are still its own.
- **On any button.** A button of a page and one of the sidebar take a `style`, and the quit button
  too: its goes over the red it starts from.

Rust writes those tokens as CSS from the parsed values, like the theme, and the UI sets them on
the button itself, through the same `--plinth-…` filter as the theme.

## The tokens

`allowed` is what a template may write: `#rrggbb` for any colour, and `#rrggbbaa` too for the
ones that may be [translucent](#transparency), a range (inclusive) for the
rest, `fixed` for the six tokens neither a template nor a theme can change, and `theme only`
for the colours of the tones, which only a theme of the catalog changes. A test
(`crates/plinth-infra/src/design_tokens.rs`) checks this table against `design/tokens.json`.

| token | type | allowed |
|---|---|---|
| `color.surface.base` | `color` | `#rrggbb` |
| `color.surface.raised` | `color` | `#rrggbb` |
| `color.surface.accent` | `color` | `#rrggbb or #rrggbbaa` |
| `color.text.default` | `color` | `#rrggbb` |
| `color.text.on-accent` | `color` | `#rrggbb` |
| `color.border.default` | `color` | `#rrggbb or #rrggbbaa` |
| `color.panel.background` | `color` | `#rrggbb` |
| `color.sidebar.background` | `color` | `#rrggbb` |
| `color.button.background.rest` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.border` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.text.rest` | `color` | `#rrggbb` |
| `color.button.background.pressed` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.background.toggled` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.text.toggled` | `color` | `#rrggbb` |
| `color.button.icon.rest` | `color` | `#rrggbb` |
| `color.button.icon.toggled` | `color` | `#rrggbb` |
| `color.button.secondary.text.rest` | `color` | `#rrggbb` |
| `color.button.secondary.text.toggled` | `color` | `#rrggbb` |
| `color.button.halo.rest` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.halo.toggled` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.shadow` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.chip.background.rest` | `color` | `#rrggbb or #rrggbbaa` |
| `color.button.chip.background.toggled` | `color` | `#rrggbb or #rrggbbaa` |
| `color.label.shadow` | `color` | `#rrggbb or #rrggbbaa` |
| `color.quit.background` | `color` | `fixed` |
| `color.quit.pressed` | `color` | `fixed` |
| `color.quit.text` | `color` | `fixed` |
| `color.tone.accent.background.rest` | `color` | `theme only` |
| `color.tone.accent.background.pressed` | `color` | `theme only` |
| `color.tone.accent.text` | `color` | `theme only` |
| `color.tone.accent.border` | `color` | `theme only` |
| `color.tone.accent.icon` | `color` | `theme only` |
| `color.tone.accent.halo` | `color` | `theme only` |
| `color.tone.accent.chip.background` | `color` | `theme only` |
| `color.tone.danger.background.rest` | `color` | `theme only` |
| `color.tone.danger.background.pressed` | `color` | `theme only` |
| `color.tone.danger.text` | `color` | `theme only` |
| `color.tone.danger.border` | `color` | `theme only` |
| `color.tone.danger.icon` | `color` | `theme only` |
| `color.tone.danger.halo` | `color` | `theme only` |
| `color.tone.danger.chip.background` | `color` | `theme only` |
| `color.tone.warning.background.rest` | `color` | `theme only` |
| `color.tone.warning.background.pressed` | `color` | `theme only` |
| `color.tone.warning.text` | `color` | `theme only` |
| `color.tone.warning.border` | `color` | `theme only` |
| `color.tone.warning.icon` | `color` | `theme only` |
| `color.tone.warning.halo` | `color` | `theme only` |
| `color.tone.warning.chip.background` | `color` | `theme only` |
| `color.tone.success.background.rest` | `color` | `theme only` |
| `color.tone.success.background.pressed` | `color` | `theme only` |
| `color.tone.success.text` | `color` | `theme only` |
| `color.tone.success.border` | `color` | `theme only` |
| `color.tone.success.icon` | `color` | `theme only` |
| `color.tone.success.halo` | `color` | `theme only` |
| `color.tone.success.chip.background` | `color` | `theme only` |
| `color.tone.info.background.rest` | `color` | `theme only` |
| `color.tone.info.background.pressed` | `color` | `theme only` |
| `color.tone.info.text` | `color` | `theme only` |
| `color.tone.info.border` | `color` | `theme only` |
| `color.tone.info.icon` | `color` | `theme only` |
| `color.tone.info.halo` | `color` | `theme only` |
| `color.tone.info.chip.background` | `color` | `theme only` |
| `color.tone.muted.background.rest` | `color` | `theme only` |
| `color.tone.muted.background.pressed` | `color` | `theme only` |
| `color.tone.muted.text` | `color` | `theme only` |
| `color.tone.muted.border` | `color` | `theme only` |
| `color.tone.muted.icon` | `color` | `theme only` |
| `color.tone.muted.halo` | `color` | `theme only` |
| `color.tone.muted.chip.background` | `color` | `theme only` |
| `color.tone.group-1.background.rest` | `color` | `theme only` |
| `color.tone.group-1.background.pressed` | `color` | `theme only` |
| `color.tone.group-1.text` | `color` | `theme only` |
| `color.tone.group-1.border` | `color` | `theme only` |
| `color.tone.group-1.icon` | `color` | `theme only` |
| `color.tone.group-1.halo` | `color` | `theme only` |
| `color.tone.group-1.chip.background` | `color` | `theme only` |
| `color.tone.group-2.background.rest` | `color` | `theme only` |
| `color.tone.group-2.background.pressed` | `color` | `theme only` |
| `color.tone.group-2.text` | `color` | `theme only` |
| `color.tone.group-2.border` | `color` | `theme only` |
| `color.tone.group-2.icon` | `color` | `theme only` |
| `color.tone.group-2.halo` | `color` | `theme only` |
| `color.tone.group-2.chip.background` | `color` | `theme only` |
| `color.tone.group-3.background.rest` | `color` | `theme only` |
| `color.tone.group-3.background.pressed` | `color` | `theme only` |
| `color.tone.group-3.text` | `color` | `theme only` |
| `color.tone.group-3.border` | `color` | `theme only` |
| `color.tone.group-3.icon` | `color` | `theme only` |
| `color.tone.group-3.halo` | `color` | `theme only` |
| `color.tone.group-3.chip.background` | `color` | `theme only` |
| `color.tone.group-4.background.rest` | `color` | `theme only` |
| `color.tone.group-4.background.pressed` | `color` | `theme only` |
| `color.tone.group-4.text` | `color` | `theme only` |
| `color.tone.group-4.border` | `color` | `theme only` |
| `color.tone.group-4.icon` | `color` | `theme only` |
| `color.tone.group-4.halo` | `color` | `theme only` |
| `color.tone.group-4.chip.background` | `color` | `theme only` |
| `color.tone.group-5.background.rest` | `color` | `theme only` |
| `color.tone.group-5.background.pressed` | `color` | `theme only` |
| `color.tone.group-5.text` | `color` | `theme only` |
| `color.tone.group-5.border` | `color` | `theme only` |
| `color.tone.group-5.icon` | `color` | `theme only` |
| `color.tone.group-5.halo` | `color` | `theme only` |
| `color.tone.group-5.chip.background` | `color` | `theme only` |
| `color.tone.group-6.background.rest` | `color` | `theme only` |
| `color.tone.group-6.background.pressed` | `color` | `theme only` |
| `color.tone.group-6.text` | `color` | `theme only` |
| `color.tone.group-6.border` | `color` | `theme only` |
| `color.tone.group-6.icon` | `color` | `theme only` |
| `color.tone.group-6.halo` | `color` | `theme only` |
| `color.tone.group-6.chip.background` | `color` | `theme only` |
| `size.panel.padding` | `dimension` | `0px to 24px` |
| `size.sidebar.width` | `dimension` | `96px to 240px` |
| `size.sidebar-indicator.height` | `dimension` | `fixed` |
| `size.button.min` | `dimension` | `44px to 96px` |
| `size.button.border-width` | `dimension` | `0px to 4px` |
| `size.touch-target.min` | `dimension` | `fixed` |
| `size.button.radius` | `dimension` | `0px to 48px` |
| `size.button.halo` | `dimension` | `0px to 24px` |
| `size.button.backdrop-blur` | `dimension` | `0px to 24px` |
| `size.page.padding` | `dimension` | `0px to 24px` |
| `size.page.gap` | `dimension` | `4px to 16px` |
| `size.sidebar.padding` | `dimension` | `0px to 24px` |
| `size.sidebar.gap` | `dimension` | `4px to 16px` |
| `font.label.size` | `dimension` | `12px to 48px` |
| `font.label.weight` | `fontWeight` | `300 to 900` |
| `font.label.line-height` | `number` | `1 to 1.6` |
| `font.label.family` | `fontFamily` | `fixed` |
| `font.sublabel.size` | `dimension` | `8px to 24px` |
| `motion.page-transition.duration` | `duration` | `0ms to 400ms` |
| `motion.press-feedback.duration` | `duration` | `0ms to 200ms` |

The defaults are in `design/tokens.json`.

## Contrast

Plinth checks contrast with the WCAG 2.x formula, against one table of pairs, `CONTRAST_PAIRS` in
`crates/plinth-domain/src/contrast.rs`. Text needs 4.5:1 against its background, and an icon
Plinth brings and a button's border 3:1 against what is around them, since neither is text. A translucent colour is measured as it looks, composited
first: a key's background over `color.panel.background`, or over `color.sidebar.background` for a
button of the sidebar with colours of its own, and a border over the background it is measured
against. The formula is "source over" in sRGB, channel by channel,
`round(fg × a / 255 + bg × (255 − a) / 255)`, so `#ffffff40` over `#11121a` is measured as
`#4d4d53`. A picture under the panel is not measured ([Transparency](#transparency) says why):

| foreground | background | needs | when |
|---|---|---|---|
| `color.button.text.rest` | `color.button.background.rest` | 4.5:1 | at rest |
| `color.button.text.rest` | `color.button.background.pressed` | 4.5:1 | pressed |
| `color.button.text.toggled` | `color.button.background.toggled` | 4.5:1 | toggled, like the lock |
| `color.button.icon.rest` | `color.button.background.rest` | 3:1 | at rest |
| `color.button.icon.rest` | `color.button.background.pressed` | 3:1 | pressed |
| `color.button.icon.toggled` | `color.button.background.toggled` | 3:1 | toggled |
| `color.button.secondary.text.rest` | `color.button.background.rest` | 4.5:1 | the sublabel at rest |
| `color.button.secondary.text.rest` | `color.button.background.pressed` | 4.5:1 | the sublabel pressed |
| `color.button.secondary.text.toggled` | `color.button.background.toggled` | 4.5:1 | the sublabel toggled |
| `color.quit.text` | `color.quit.background` | 4.5:1 | `Quit` |
| `color.quit.text` | `color.quit.pressed` | 4.5:1 | `Quit` pressed |
| `color.button.border` | `color.panel.background` | 3:1 | on a page |
| `color.button.border` | `color.sidebar.background` | 3:1 | in the sidebar |

An icon on its [chip](#the-chip-behind-the-icon) is measured apart, by `chip_failures` in the
same file, because it takes three layers: the chip over the key, and the key, if translucent,
over what is behind it, `color.panel.background` or `color.sidebar.background`. A transparent chip is not measured, since the icon is measured
against the key already:

| foreground | on the chip | over the key | needs | when |
|---|---|---|---|---|
| `color.button.icon.rest` | `color.button.chip.background.rest` | `color.button.background.rest` | 3:1 | at rest |
| `color.button.icon.toggled` | `color.button.chip.background.toggled` | `color.button.background.toggled` | 3:1 | toggled |

- **Every theme of the catalog meets every pair**, with its own colours and with each of the
  twelve tones over them. A test of the catalog
  (`every_theme_tone_and_state_meets_its_pair`, in `crates/plinth-infra/src/design_tokens.rs`)
  fails otherwise, and names the theme, the tone, the pair and its ratio.
- **A template is warned, never refused.** Its theme is checked against the whole table. Each
  button and each of its faces with colours of its own, a [`tone`](#tones) or a
  `style`, is checked in the pairs those colours take part in: its text, its icon and its
  sublabel at rest and pressed, or toggled for how the lock and the mouse button are while they
  are on, and its border on what is behind it, the panel or the sidebar; and
  its icon on its chip, where
  those colours give the chip, the icon or the key. Each pair that falls short is listed once, with the button, its tone
  and the ratio, and the template loads as it is.
- **The drawing of a [`widget`](#widget) is always told from its key**, at 3:1: a colour it takes
  from the theme or from the button that falls short goes lighter or darker, in its own hue, just enough. Over
  the button's `image` it is measured against the key all the same. One the template writes
  [for it](#what-a-template-changes-of-a-widget) is painted as it is, and listed if it falls short; over a
  picture, it is said that it cannot be measured.
- **Over the picture of the whole panel nothing is measured** of a button of the sidebar that
  depends on it: its border, and what goes on a translucent key. The section **Buttons** of Plinth
  settings says so. One of a page is still measured over `color.panel.background`.
