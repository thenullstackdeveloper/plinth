# Theming a template

A template can change how the panel looks with an optional `theme` block: it picks a theme of
Plinth's catalog, and may override some of the design tokens in
[`design/tokens.json`](../design/tokens.json) over it; every token it does not mention keeps the
theme's value. The rest of the template format, field by field, is in
[The template format](templates.md). A template without a `theme` looks like the theme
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
    [`panel_background`](templates.md#backgrounds): nearly clear keys, dark at 35 % and lighter
    when pressed, so the picture runs on through them, with a pale 1px border and a radius of
    16px. Each tone is a border and an icon in a pastel colour of its own, with white text, and
    the label has a black shadow at 80 %. As with `neon`, a light picture under it lowers the
    real contrast of the labels, which Plinth cannot measure;
  - `arte`, for keys that are tiles of art, each with a frame as its `image` and an
    [`icon` over it](templates.md#label-icon-image-and-hide_label): no border, as the frame is
    the border, and a radius of 4px, on opaque keys of a warm near-black. The icons are gold,
    each tone gives its icon a colour of its own, and the pale gold labels have a black shadow at
    80 %. The same frame on every key is one file of the template, however many keys show it.
  - `cristal`, dark glass over one picture across the whole panel, a template's
    [`panel_background`](templates.md#backgrounds): keys of a deep blue at 40 % and lighter when
    pressed, which [blur](#the-backdrop-blur) the picture behind them by 14px, with a soft black
    [drop shadow](#the-halo-and-the-shadow-of-a-button), a white 1px border at 45 % and a radius
    of 16px. The text is white, the [sublabel](#the-sublabel) a pale grey-blue, and the label has a
    black shadow at 60 %. Each tone is a border and an icon in a pastel colour of its own, white
    text, and a [chip](#the-chip-behind-the-icon) of that colour at 22 % behind the icon; no tone
    gives a halo. A toggle that is on turns the key sky blue. As with `continuo`, a light picture
    under it lowers the real contrast of the labels, which Plinth cannot measure, and the keys stop
    blurring while the pages fade into each other. The picture can also
    [move](templates.md#formats), at a cost.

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

An [icon Plinth brings](templates.md#icons-plinth-brings) is painted in
`color.button.icon.rest`, and in `color.button.icon.toggled` on a toggle that is on. An icon from
a file keeps its own colours.

The icon follows the text of its layer. Each layer is resolved on its own, in this order: the
theme of the catalog, the template's `theme`, the button's [tone](templates.md#tones), its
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

The [`sublabel`](templates.md#sublabel) of a page button, the smaller line under its label, has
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
icon comes from a file or is [one Plinth brings](templates.md#icons-plinth-brings). It is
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
  `color.button.shadow`. A [tone](templates.md#tones) gives its own halo,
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
  [one Plinth brings](templates.md#icons-plinth-brings), has the chip; a button without one has
  none, whatever the colour says.
- **Who gives it.** A theme of the catalog and a template's `theme` give both. A button's
  [`style`](#per-button-style) and a face's give `color.button.chip.background.rest`. A
  [tone](templates.md#tones) gives its own chip, `color.tone.<tone>.chip.background`,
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
[panel background](templates.md#backgrounds), a page's background or the panel's colour. It is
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
[background picture](templates.md#backgrounds), shows through it. Rust writes a colour back as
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
  [`tone` and `style`](templates.md#the-quit-button).
- `size.touch-target.min` (44px, WCAG 2.5.5 target size): no sidebar button shrinks below a finger.
- `size.sidebar-indicator.height` (24px): the height of the strip at the top of the sidebar that shows
  where you are. Its text has a fixed size too, half the strip, so a theme cannot push it out.
- `font.label.family`: the panel uses the system font; fonts are not loaded from templates.

### Tokens only a theme changes

The colours of the [tones](templates.md#tones), `color.tone.<tone>.background.rest`,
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
[`position`](templates.md#position)), so a `grid` that does not fit is refused the same way.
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
  the button's [`tone`](templates.md#tones), if it has one, or the template's `theme`, and its
  neighbours keep the whole theme. A face's `style` goes over the button's.
- **On the lock and the mouse button, also while they are on**, if they have a
  [state of their own](templates.md#a-button-of-two-states): the same eight tokens then go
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
  button and each of its faces with colours of its own, a [`tone`](templates.md#tones) or a
  `style`, is checked in the pairs those colours take part in: its text, its icon and its
  sublabel at rest and pressed, or toggled for how the lock and the mouse button are while they
  are on, and its border on what is behind it, the panel or the sidebar; and
  its icon on its chip, where
  those colours give the chip, the icon or the key. Each pair that falls short is listed once, with the button, its tone
  and the ratio, and the template loads as it is.
- **The drawing of a [`widget`](templates.md#widget) is always told from its key**, at 3:1: a colour it takes
  from the theme or from the button that falls short goes lighter or darker, in its own hue, just enough. Over
  the button's `image` it is measured against the key all the same. One the template writes
  [for it](templates.md#what-a-template-changes-of-a-widget) is painted as it is, and listed if it falls short; over a
  picture, it is said that it cannot be measured.
- **Over the picture of the whole panel nothing is measured** of a button of the sidebar that
  depends on it: its border, and what goes on a translucent key. The section **Buttons** of Plinth
  settings says so. One of a page is still measured over `color.panel.background`.

## How a theme reaches the panel

1. The loader checks the shape with the template schema, then each entry in order: the token
   exists, it is themeable, the value parses as the token's type, and it is in range. The
   entries go over the theme `base`, or `default`, and then the aliases left take their role's
   value.
2. The resolved theme (every token, default or overridden) is written back as CSS from the
   parsed numbers, never from the template's text: `--plinth-color-button-background-rest: #1e1e2e`.
   The variable name is the token path with dots turned into dashes.
3. The UI sets those variables on `.panel`, and only names `--plinth-…` with values made of
   letters, digits, `#`, `.`, `,`, `-` and spaces; nothing with a parenthesis, so no `url(`.
4. `--plinth-` names tokens and nothing else: a value the UI computes for itself, like the key
   size, the long-press time or a loop's beat, goes in a `--rt-…` property. `.panel` carries the
   theme's name in `data-plinth-theme` for tests only, and no rule of `panel.css` depends on it:
   a theme changes the panel through its tokens alone. `crates/plinth-tauri/tests/css_tokens.rs`
   checks `panel.css` against the catalog both ways: every `--plinth-` name it writes is a token,
   and every token is read there or comes in another way (a layout token, a role, a tone colour).

## The token file

`design/tokens.json` and the themes' `design/themes/*.tokens.json` are read by a strict profile
of the [Design Tokens Format 2025.10](https://www.designtokens.org/tr/2025.10/format/): a subset
of the format, never an extension of it. Each file names the official schema in `$schema`
(`https://www.designtokens.org/schemas/2025.10/format.json`), which the reader accepts at the
root and ignores.

What the profile takes:

- **Six types**, inherited from the nearest group: `color` (`srgb`, with a six-digit `hex` that
  matches its `components`, and an optional `alpha` from 0 to 1 with at most two decimals, whose
  byte is `round(alpha × 255)`: `0.85` is `d9`), `dimension` (whole `px`), `duration` (whole `ms`), `fontWeight` (a
  whole number from 1 to 1000), `number` (at most two decimals, not negative) and `fontFamily` (a
  list of names).
- **Names** in lowercase kebab case, and token paths of two to five names.
- **Aliases** as a whole `$value`, `"{color.surface.base}"`, to a token of the same type with a
  value of its own.
- **`$description`** (a string), **`$deprecated`** (true, false or a string) and
  **`$extensions`** (an object), of which the reader uses only `dev.plinth`.

What it refuses, and why:

| Left out | Why |
|---|---|
| Composite types (`border`, `shadow`, `typography`, `gradient`, `transition`, `strokeStyle`) and `cubicBezier` | The panel has nothing to paint with them; every token becomes one CSS value written from numbers |
| Other colour spaces, a colour without `hex`, a `hex` of eight digits, an `alpha` outside 0 to 1 or with more than two decimals | The panel is sRGB, contrast is measured there, and the CSS is written as `#rrggbb` or `#rrggbbaa`; DTCG keeps the alpha out of `hex` |
| `rem`, fractions of a pixel, seconds, weight keywords like `bold`, a family as one string, negative numbers | Each type has one exact form, so no value is ever converted |
| One-name paths, names outside kebab case | A path is also the key a template writes and, with dashes, the CSS variable |
| An alias of an alias, a cycle, an alias to another type, an alias inside a value, `$ref`, `$extends`, `$root` | Every alias resolves in one step when the catalog loads, and nothing inherits from elsewhere |
| Any other `$` key, and `$schema` below the root | Nothing is ignored by accident |

The official test suite and schemas of the Design Tokens Community Group are copied into
`crates/plinth-infra/tests/dtcg/`, at a fixed commit and under their own licence (its
`README.md` says which). `crates/plinth-infra/tests/dtcg_conformance.rs` holds the reader to
them:

- **Every negative fixture is rejected.**
- **The positive fixtures inside the profile load.** They are listed by hand in
  `PROFILE_ACCEPTS`; every other positive writes something from the table above and has to be
  rejected with an error, never a crash.
- **Every token file of the catalog satisfies the official schema**, validated offline: each
  schema is registered under its `$id`.
