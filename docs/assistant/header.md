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
5. **The line «Your panel fits up to R rows × C keys»**, in Plinth settings (Plinth's icon in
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
- **The sidebar**: at most 5 buttons, one column (`col: 0`, `row` 0 to 4), with no `image`,
  `style`, `row_span` or `col_span`. Keep `Lock` (`app.toggle_lock`) and `Quit` (`app.quit`);
  the quit button takes no `icon`.
- **`keys` or `action`, never both** on one button (nor `steps`, `hold`, `loop` or `repeat`
  with either).
- **Quote every `keys`**: `keys: "1"`, `keys: "shift+2"`, `keys: ";"`. Unquoted, YAML reads
  `1` as a number. Inside double quotes the `\` key is written `"\\"`.
- **`schema_version: "1"`**, quoted, and `metadata` with `game`, `version` and `author`, all
  three as quoted text.
