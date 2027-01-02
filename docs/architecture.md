# Plinth Architecture

Plinth follows a **hexagonal (ports & adapters)** architecture. The goal: the product logic
(what a panel is, what actions exist, how they are dispatched) must not depend on **any**
external detail — not the UI framework, not the operating system, not the specific game, not
the template format.

> **Status:** the core (`domain` + `application` + `infra`) and the `plinth-tauri` layer
> (composition root + React UI) are implemented and tested; the panel ships as a Windows
> installer.

## Guiding principle

```
plinth-domain        ← (nothing)              pure: product language, game-agnostic
plinth-application   → domain                 use cases + port definitions (traits)
plinth-infra         → application, domain    adapters: uinput, SC keybinds, templates, config…
plinth-tauri (bin)   → infra, application…    composition root + Tauri commands
```

Dependencies only point **inward**. The domain knows no one; adapters know the core, never the
other way around. This boundary is **compiler-enforced**: the infrastructure crates aren't even
available to `domain`/`application`, so a `use evdev` / `use tauri` in the core **won't
compile**. `scripts/fitness.sh` additionally checks this in CI by catching infra imports in the
core.

## Layers

### `plinth-domain` — pure, game-agnostic
- **`Action`**: a **closed** enum, `Action::App(AppAction)` | `Action::Game(GameAction)` |
  `Action::Keys(KeyMacro)` | `Action::Sequence(Sequence)` | `Action::Hold(KeyMacro)`, a key a
  gesture leaves down until the next gesture of its button | `Action::Loop(LoopAction)`, a body
  (a `Sequence`) a gesture starts sending every `every` until the next gesture of its button |
  `Action::Repeat(RepeatAction)`, keys sent every `every` while the pointer stays on its button.
  `build` keeps a hold to a single chord (`HoldNeedsOneChord`), a loop to at least
  `LoopAction::MIN_EVERY` (10 ms, `EveryTooShort`), to no panel step (`NotAllowedInLoop`) and to
  a body within `MAX_PLAN` (`SequenceTooSlow`), a repeat to that same `MIN_EVERY` and to a
  button with no `long_press` or `double_tap` (`RepeatWithGestures`), and a button to one action
  that keeps running, counting every gesture (`TwoRunningActions`); `Component::stop_on_key`, only on a button with a hold
  (`StopOnKeyWithoutHold`), says whether its hold is forgotten when its key goes up on the
  keyboard (`stops_on_key`, `true` by default). There is no `Raw(String)` variant →
  running an arbitrary command is **unrepresentable** by construction. This is the security
  boundary expressed as a type. `AppAction::Launch(LauncherName)` (`app.launch:<name>`) only
  names a launcher: a `LauncherName` is 1 to 32 of `a-z`, `0-9`, `_` and `-`, so it can hold no
  path or command, and what it opens lives outside the template, behind the `Launchers` port.
- **`Template::shown`**: the template as the panel shows it with the launchers a predicate lets
  through, without what is left with nothing to show. In each pass an action goes when it opens
  a hidden launcher or when it, or one of its steps, points to a page of the root or a folder
  that is gone (`Action::references`): a button whose tap goes is not there, and its page keeps
  the grid it had (a `Page` remembers the least grid it spans), so its cells stay empty; a
  `long_press` or a `double_tap` that goes is not there and its button stays. Then a page with
  no button goes (a navigation button counts), and a folder with no page, or with a page
  without a way back (`is_way_back`, on the page or in the pruned sidebar), goes. Passes repeat
  until one changes nothing. If no page of the root is left, the template's first stays, empty,
  with its grid; `home` is the first page left. `DeckIndex`, `visible`, `views`,
  `find_component` and `folder` read the pruned lists, so the page dots, the swipe and every
  lookup follow. Pure: the panel calls it with `Launchers::shows`.
- **Languages** (`language.rs`): a `LanguageTag` is `es`, `es-ES`, `pt-BR` or `zh-Hans` (`parse`, which
  refuses any other spelling with `BadLanguage`; `from_system`, which cuts a name of the system from
  its end until it is one; `base`, `es` of `es-ES`). `Component::languages` maps each language to a
  `LanguageEntry`, the actions of its tap, its long press and its double tap, its label and its sublabel, each
  `None` to keep the button's own; `Face::languages` to a `FaceEntry`, its label and its sublabel; `Page::names` and
  `Folder::names` to a `DisplayName` (`with_names`). A text with its languages beside it
  (`label: { en: …, es: … }`) is the same model: the adapter gives the English as the button's own and
  the rest as its entries, and says so with `TemplateBuilder::english_base`.
  `text_languages` and `key_languages` are the languages that change a text and a key.
  `Template::language_for` picks one for all the texts: with an English base, with `choose`, English
  included; without it, the first preferred, exact or by its base, or none. `spoken_language` is the
  one it is read in, `None` when nothing says it, and `missing_texts` counts what each one lacks.
  `keys_language_for` picks the one of the keys, by the same rule, from the first language of the system alone.
  `in_language` is the template with its texts in one language and its keys in another, through the
  private `localize`, and keeps every entry; `writing_numbers_in` leaves in each `Show` the decimal mark of a
  language (`decimal_mark`, compared with the browser's in `decimal-marks.test.ts`). `build`, as its last
  step, runs every check again on the template as it is in each language it declares, in their
  order (`localize` on a copy of the builder): what fails there is `InvalidCode::InLanguage`,
  in the same place, written as the inner message followed by `` (language `es`)``. A language
  entry of `languages` gives at most one of `keys`, `action` or `steps`, which the schema enforces.
- **`Step` / `Sequence`** (`step.rs`): a button's `steps`. A `Step` does exactly one thing:
  `Keys` (a `KeyMacro` and a `hold`, zero for a tap; only a single chord is held), `Wait`, `Game`
  (a `GameAction`, whose keys come from the provider) or `App` (an `AppAction`). A `Sequence` is
  1 to `MAX_SEQUENCE_STEPS` steps, each wait and hold within `MAX_STEP_MS`, never ending with a
  wait, and never `Quit`, `ToggleLock` or `Launch`, which can only be the whole action of a
  gesture (`NotAllowedInSteps`; a loop's body is a `Sequence`, so this holds there too); `Sequence::new` is the only way to one. `Sequence::min_duration` counts
  its keys with `KeyBinding::duration`, a game step as a tap, the gaps between steps that send
  keys and the waits, and `TemplateBuilder::build` refuses a sequence longer than `MAX_PLAN`
  (`SequenceTooSlow`, which says how long it takes). By default the lock lets a sequence through,
  as `keys:`, unless one of its steps navigates. `Action::references` names what every step
  points to, so the references, the reachable folders and the ways back of a folder count every
  step.
- **`Gesture`** (`gesture.rs`): `Tap`, `LongPress` or `DoubleTap`, the human gesture a press
  was made with, or `Down`, the pointer going down on a button whose tap is a `repeat`, which
  the UI says and no template writes (it is not in `Gesture::ALL`), and `GestureTimes`, the template's: how long a press is held before it is a
  long press (`long_press_ms`, 400 ms by default, from 300 to 1500) and how soon a second tap
  makes a double tap (`double_tap_ms`, 300 ms by default, from 150 to 500).
  `GestureTimes::new` refuses a time out of its range (`GestureTimeOutOfRange`). Every button
  has a tap, its `action`; a `Component` may also have a `long_press` and a `double_tap`, each
  another `Action`. `Component::action_for(gesture)`
  is the one place that says what a gesture fires (`None` for one the button lacks; for `Down`,
  the tap's action only when it is a `repeat`), and
  `Component::lock_rule_for(gesture)` what the lock does to it: the button's
  `disabled_when_locked` for every gesture, or the default of that gesture's action. `build`
  checks every gesture's action as it checks the tap's (the time of its steps, its references,
  the folders it opens and the ways back), refuses `Quit` and `ToggleLock` as a gesture's
  action (`NotAllowedInGesture`) and any gesture but the tap on the quit button or the lock
  toggle (`OnlyTap`), so a long press or a double tap can never ask to close Plinth.
- **`KeyMacro` / `KeyChord`**: the literal keys a template writes. A chord is a key with the
  modifiers held around it; a macro is 1 to 16 chords fired on one tap. A macro is the 1.0
  authoring form: `KeyBinding::from_macro` turns it into the binding a press sends.
- **`Template`**: an **immutable** aggregate root (pages, folders, components, sidebar) with
  its invariants (unique IDs, valid references, every folder reachable and every folder page
  with a way back on screen). An invalid `Template` is unconstructable (smart constructors). A
  **`Folder`** is a deck of pages like the root's, with its `FolderId` and its `AfterPress`
  (`Close`, `Home` or `Stay`); a page is a `Container::Page` named by its `ViewKey`, so a
  folder's page is never mistaken for a root page at the same position. Every check that covers
  all components walks `Template::containers()` (the root's pages in order, then each folder's
  in the order declared, then the sidebar); a rule that depends on the kind of container
  matches on it exhaustively. `Template::visible(&ViewKey)` is the one place that says what a
  view shows: its page and the sidebar. The fit check walks `Template::views()`, in the same
  order, and a press is checked against it.
- **`RuntimeState`**: the only **mutable** entity: a `NavState` (the page of the root deck and
  the folders open over it, none twice), the lock, the sidebar side and what the buttons keep
  running, `active`: an `Activity` by `ComponentId` (`Holding` a chord, `Looping` or
  `Repeating`). Every app action goes
  through `RuntimeState::apply`, whose first step, `permits`, is the one lock gate. It takes the
  button's `LockRule` (`Blocks` or `Allows`): what its `disabled_when_locked` says, or, when the
  template does not say, `LockRule::default_for` its action (navigation and quit are blocked,
  keys, a hold, a loop, a repeat, game actions and the sidebar side are not). While locked it refuses a `Blocks`; the
  lock toggle always passes, so the panel can always be unlocked. `RuntimeState::lock_allows`
  is the one place that decides, for `permits`, a press and a key's availability. It answers with a
  `NavTransition` (`Next`, `Prev`, `Push`, `Pop`, `Replace` or `None`). A refused change is a
  `Refusal` (`LockEngaged`, `Edge`, `NotAvailable`, …) and changes nothing; the host answers
  it with the view unchanged.
- **Views** (`view.rs`): a page is named by the `PageId` its template declares (required,
  unique within its deck), a folder by a `FolderId`, and what is on screen by a `ViewKey` (a
  `DeckId` and a `PageId`). `Display` is for people (`page main`); `to_wire()`/`FromStr` is
  the transport form (`root/main`), used only by DTOs and commands. `app.go_to_page:<id>`
  names the page by its id. A page or a folder may also carry a `DisplayName`, its `name`
  for people. Each view Rust sends says where it sits (`LocationDto`, from `CurrentView`):
  its deck, the page's place in it and how many pages it has, the `trail` of open folders,
  outermost first (none at the root), each as a `Crumb` with its id and the name to show
  (its `name`, or its id without one), and the page's `name` (`pageName`, `null` without
  one). Rust resolves the names; the sidebar's strip only draws them.
- **`ScanCode` / `Stroke` / `KeyBinding`**: the one keystroke model, decoupled from any OS
  subsystem (the values are evdev key codes, but the name and type belong to the domain). A
  `Stroke` is a chord pressed, held for a `Duration` (zero is a tap), then released; a
  `KeyBinding` is 1 to 16 strokes in order with a `gap` before every stroke but the first. A
  game's keybind provider gives a gap of zero; a template's `keys:` gives 30 ms.
  `KeyBinding::duration` says where a binding started at 0 ends, by the same rule a press
  follows. The bounds and timings live in one table, `limits` (`MAX_STROKES`,
  `MACRO_STROKE_GAP`, `MODIFIER_SETTLE`, the 40 ms a chord's modifiers are down before and after
  its key, and the bounds of a sequence: `MAX_SEQUENCE_STEPS`, `MAX_STEP_MS` and `MAX_PLAN`, the
  3 seconds a press may take), with the 1.0 values.
- **`ActionCatalog`**: the authority on which actions are legal.
- **`ThemeCatalog` / `Theme`** (`theme.rs`): the closed set of design tokens with their kinds,
  defaults, ranges and whether a template may change them, and the theme resolved from a
  template's overrides. Values are integers and fixed point (`Hundredths`), so `Template` stays
  `Eq`. `Template::check_fit(PanelSize)` rejects a template whose page grids or sidebar do not fit
  the window. Its sums are those of `check_fit_in(Room, key)`: a `Room` is the size of a panel, whether its sidebar
  is a column beside the page or a row (`BarShape`), and the least its buttons measure. `Room::beside` is the one of
  this computer. `TemplateBuilder::build` is the only way to a `Template`: it takes the declared
  version as a required part and checks pages, ids, overlapping cells, looks, references and
  images, in that order.
- **Images** (`image.rs`): an `ImagePath` is a safe path inside the template's folder, and its
  extension promises an `ImageKind`. The domain never reads a file: the loader gives it the
  `ImageFacts` of each one (format, width, height, length, whether it is animated), and
  `ImagePolicy::check` decides whether it may serve its `ImageUse` (a button image, an icon or a
  background), in this order: animated, a format other than the extension's, then the width and
  height, then the bytes, against the limits of that use. Each `ImageProblem` becomes the
  `InvalidCode` its message is written from.
- **`testing`** (behind the `testing` feature, which `plinth-application/testing` turns on):
  fixture builders, `ComponentBuilder` and `TemplateFixture`, so a new field is written once and
  not in every test.
- **Errors** (`error.rs`): a template that cannot be built is a `TemplateInvalid { at, code }`:
  `code` (`InvalidCode`) says what is wrong and `at` (`Location`: the template, a page or a
  component) says where, and its text is the 1.0 message word for word. A request the panel
  refuses at run time is a `Refusal`. `DomainError` keeps only the run-time errors the user
  sees, `ActionNotBound` and `UnknownComponent`. Infra hands the host a
  `TemplateError`, which says what is wrong and where as types: the host writes it in each language.

### `plinth-application` — use cases + ports
- **Use cases**: `press`, `release_all`, `release_repeat`, `stop_repeats`, `check_held`, `loop_failed`, `query_render_state`, `navigate`, `toggle_lock`, `switch_sidebar_side`, `load_template`, `refresh_keybinds`.
  `press` takes the `Gesture` it was made with: a gesture the button lacks is
  `Refusal::NoGesture`, before anything is sent; then the lock asks the gesture's rule, the
  gesture's action is compiled, and a folder's `after_press` looks at that action. The view
  says, for a button with a long press or a double tap, whether each would go through now
  (`ComponentView::long_press`, `ComponentView::double_tap`), never what it sends, and what a
  button keeps running (`ComponentView::active`, an `ActiveView` without keys).
  A button with something in `RuntimeState::active` stops it with any gesture it has, through
  the lock, instead of firing that gesture's action. A `Hold` is no plan (`compile` gives it an
  empty one): `press` puts its chord down, the modifiers `MODIFIER_SETTLE` before the key, and
  takes note of it; letting it go sends the key up and the modifiers `MODIFIER_SETTLE` later.
  A `Loop` compiles to one round of its body, as a sequence (a game action with no key refuses
  the gesture before anything starts); `press` hands it to `Background::start` as a `LoopJob`
  with its `every`, sends nothing itself and takes note of it (`Activity::Looping`). The view
  calls a loop's button `steps`. A `Repeat` compiles to its keys once: a tap sends them once and
  starts nothing; `Down` hands them to `Background::start` as a `LoopJob` with its `every`, sends
  nothing itself and takes note of it (`Activity::Repeating`), and a `Down` on a repeat that runs
  starts it over instead of stopping it. The view calls a repeat's button `keys`.
  `release_repeat` stops and forgets the repeat of one button, and nothing else it runs;
  `stop_repeats` stops every repeat; both say whether the view changed. `loop_failed` forgets a
  loop or a repeat that stopped by itself after a send that failed, and says whether the view
  changed.
  `release_all` stops everything that runs, button by button: a held chord goes up and a loop or
  a repeat is told to stop (`Background::stop`). `press` calls it when a press turns the lock on.
  `check_held` reads, through `KeyStateReader`, the key of every chord a hold keeps down on a
  button that stops on its key (never its modifiers), and forgets the hold once two readings in
  a row see it up (`Activity::Holding::missed`; a reading that sees it down starts over). It
  never sends the key, already up; the modifiers Plinth put down around it go up in reverse
  order, so none stays down once nothing holds them. It answers whether it forgot one; `watches_held_keys` says whether it
  has a key to read.
  `read_sources` reads, through `SystemReadings`, the source of each button it is given that
  shows one (`Component::show`), asking each method of the port once at the most however many
  buttons need it, keeps each reading in `RuntimeState::readings` (`Reading::Unavailable` when
  it fails) and answers whether the value or the face of a button changed. It takes no
  `InputSender`: a reading never sends a key. `press` works on each button as it shows for its
  last reading, and `query_render_state` for what `reading_now` gives: that same one, but for the
  lock and the mouse button (`Component::panel_toggle`), whose state is the lock of the
  `RuntimeState` and the `mouse_guard` the host passes, never a count of taps (`Component::faced`, which writes the value where the
  label says `{value}`); a button with no tap (`Component::action` is `None`) has no gesture, and
  its view has `ActionKind::None`.
- **`plan`**: a press as data. `compile` turns an action into a `Plan` (`TimedOp`s, each an
  `Op::Emit` batch of keys or an `Op::Apply` app action at its time from the start, plus
  `on_success`), and `run_plan` carries it out. `send_plan` carries out a plan of keys and waits
  only, such as one round of a loop, without a state; like `run_plan`, a `KeyTracker` lets go of
  what is still down if a send fails. `send_plan_until` does the same with each wait handed to a
  function that answers whether to go on: on a stop, what is down goes up and nothing else is
  sent (`Sent::Stopped`). The application knows nothing of how the wait is cut.
- **One keyboard for every panel** (`key_hub`). `KeyHub` has the only sender of the system, and
  each panel (`PanelId`: that of this computer, or that of a device by its `DeviceId`) and each of
  its loops sends through a `HubSender` of its own.
  - It notes who has each key down, of what the system took. A down always goes out; an up only if no
    other panel wants the key down, so the last one lets it go. `check_held` tells it with `forget` the key
    the user let go by hand, or it would stay in that panel's name and never go up. If another panel put
    it down between that look and `forget`, its up was kept back: it goes out then, once nobody wants the key.
  - **A chord is not mixed.** From the moment a panel puts a modifier down until it lifts it, the
    sends of the others wait, `CHORD_WAIT` (200 ms) at most; over that it is a key somebody holds, and
    it counts for the others as on a keyboard. Those that wait go in the order they came. A panel
    alone never waits. **The limit:** the 200 ms are counted from the first modifier until the panel has
    none down. Two chords of one panel that overlap, such as a loop's and a press's, are one for the others,
    and if together they last longer, the keys of another panel can land inside the second.
  - **An up the system refuses** leaves the key in its panel's name, as owed: the panel has forgotten
    it by then. It is tried again (`retry`) at the start of the panel's next press, at each round of
    its loops, before the modifiers of a held chord go up and at the end of `release_all`. What went
    in of a batch that was cut short is owed too. A key that is only owed keeps down nothing of
    another panel, and the up of any of them settles it for all. With the PC locked the system may
    refuse the ups of every panel, so `retry_all` tries them as the session is unlocked
    (`visibility::retry_if_unlocked`). The lock of a panel does not answer for a key of before.
  - `gone` is for a panel that is no longer there: it lifts at once what only that one had, and what
    it had waiting is not sent and fails. What it sends later goes out as ever, so its loops are
    stopped first.
  - The system is sent to with the hub's lock taken, so what is noted is in the order it was sent;
    waiting lets the lock go. It is the last lock of all: a panel may take it, and nothing is taken
    with it. If a send panics, what it may have put down is owed by its panel.
- **Outbound ports (traits)** — the consumer owns the interface:
  - `InputSender` — emits input events (uinput). *(heavyweight port: OS portability)* Two more
    methods do nothing by default: `forget` (a key is up already, let go on the keyboard) and `retry`
    (send again the keys that were to go up and the system did not take). A panel's is a `HubSender`.
  - `GameKeybindProvider` — resolves `GameAction` → binding by reading the game's config.
    *(heavyweight port: everything game-specific lives here; game #2 = a new impl, the core
    doesn't change)*
  - `TemplateSource` — loads an already-validated template.
  - `Clock` — the waits of a plan: a stroke's `hold` and a binding's `gap` (testable timing).
  - `Background` — runs the loops and the repeats of the buttons away from the press that started them:
    `start` a `LoopJob` (a compiled `Plan` of keys and waits, and its period), `stop` one and
    `stop_all`. Called with the panel taken, so `stop` never waits for a loop. `NoBackground`
    runs nothing; it is the panel's default. The app's is `plinth-tauri`'s `ThreadBackground`.
  - `KeyStateReader` — whether a key is down on the keyboard now, whoever put it there. Asked
    only for the key of a held chord, while it is held, with the panel taken. On Windows,
    `key_state_windows`; elsewhere `key_state::NullKeyState`, which answers down, so a hold never
    goes off by itself; it is also the panel's default.
  - `SystemReadings` — what the buttons show of the system Plinth runs on: `local_time`
    (`ReadError` when it cannot be read). Asked from the reading thread, with the panel taken,
    so every method answers at once. `NoReadings` reads nothing (every value shows as not
    read); it is the panel's default and the reader of every platform but Windows, whose is
    `plinth-infra`'s `WindowsReadings`. `FakeReadings`, in `testing`, answers what a test sets
    and counts the calls of each method.
  - `Launchers` — what a template's `app.launch:<name>` opens: `shows` says whether a launcher
    is on the panel (defined, not hidden by the user, and installed), `launch` opens it (`LaunchError`). A
    press never opens one: `Outcome::launch` names it, `Panel::answer_press` hands it on in
    `Answer::launch`, and the `press` command opens it with `Panel::launchers()` **once the
    panel's lock is let go**, so the panel keeps answering while the application starts.
    `NoLaunchers` shows none; it is the panel's default. The app's is `plinth-infra`'s
    `TableLaunchers`; `ShowAllLaunchers`, in `testing`, shows every one and takes note of what
    it opens.
  - `ConfigStore` — preferences (sidebar side, last template).
  - `WindowPlacement` — shows the panel window without activating it, restored if the system
    minimized it (as it does when the panel's display is removed): the panel never takes the
    focus. On Windows, `window_placement` calls `ShowWindow(SW_SHOWNOACTIVATE)`; on Linux it is a
    no-op (Hyprland rules). Moving and sizing the panel on the display the user chose stays with
    `plinth-tauri`'s `window` module, which needs Tauri's view of the displays.
  - `DisplayWatcher` — tells when the system's displays change (one connected or removed, or a
    resolution changed), without saying what changed. On Windows, `display_watch` keeps a hidden
    top-level window that gets `WM_DISPLAYCHANGE`; elsewhere a no-op never calls. On each change
    `plinth-tauri`'s `displays` module makes the startup decision again with what is saved and
    the displays connected now, and moves the panel; nothing is saved.
  - `DisplayNames` — how the system calls each display, by its id, for the user to recognise it in
    the settings. On Windows, `display_names` asks `QueryDisplayConfig` for the name each monitor
    gives of itself; elsewhere it says nothing, and a display is called by its id.
  - `ScreenWatcher` — tells when nobody can see any display (`ScreenNotice`): they went off or came
    back, the session was locked or unlocked, or somebody connected to it. On Windows,
    `screen_watch` keeps a hidden window that Windows tells when the displays go off, on or dim,
    and when the session is locked, unlocked or connected to (one of the two is enough to go on);
    elsewhere a no-op never calls. What is done about it is in `plinth-tauri`'s `visibility`.
  - `FrontAppReader` — which application is in front (`Front`: an application, the desktop, or
    something the user only goes through), and whether a run of a program is still open. On
    Windows, `front_app` reads the window in front and the file name of its program;
    elsewhere everything passes. `ApplicationsStore` keeps the template of each application;
    `applications_fs` does it in `applications.json`. `OpenApps` lists those with a window the
    user can go to, for Plinth settings, and says how a program is called (`open_apps`: its
    `FileDescription`). What is made of both is in
    `app_templates`: `AppFollow` says which application is in use, once it has been in front for
    `STEADY` (500 ms), and which template it wants.
  - `DeviceStore` — the devices that were paired and what was chosen for each (`Devices`). `devices_fs`
    does it in `devices.json`, written apart and then put in its place. One that cannot be read, or has
    something this version does not know, is an error and is never written over; `set_aside` keeps it as
    `devices.broken.json`. Its `DeviceConfig` is the `ConfigStore` of the panel of one device.
  - `CursorKeeper` — puts the mouse pointer back where it was before a finger touched the panel.
    A touch on the screen moves the pointer to the point touched, and a game that aims with it
    (a WoW `[@cursor]` macro) would read the panel's position. It is restored twice, and only
    after a touch, never after a mouse click: in a press made with a finger, **before** any key
    goes out (`Panel::press` with `touch`, even when the press is then refused), and 100 ms after
    the last finger leaves the panel, through the `touch_ended` command, which also covers a
    swipe and a touch between the keys. `touch_ended` puts the pointer back before it takes the
    panel's lock, which a press holds through the waits of a macro, so the composition root gives
    the same keeper to the panel (`Panel::set_cursor_keeper`) and to the Tauri state; only then
    does it take the lock, to stop every repeat (`Panel::stop_repeats`), for a lift the UI lost,
    and, with the lock let go, emits `panel-changed` if one ran. `NoCursorKeeper` never moves the pointer;
    it is the panel's default and the keeper wired outside Windows. On Windows the keeper is
    `plinth-infra`'s `cursor` adapter.
  - `SingleInstance` — claims the right to be the only Plinth running for this user. `claim`
    gives an `InstanceLock`, held while Plinth runs, or nothing if another Plinth holds it; an
    `InstanceError` if it cannot tell. At the very start of `run()`, before Tauri builds anything,
    `plinth-tauri`'s `instance` module ends a second Plinth at once and silently, and lets Plinth
    run when the check fails. The adapter is chosen by platform in `plinth-tauri`, so another
    mechanism (such as Tauri's single-instance plugin) would be one more adapter of this port.
- `editing` — a template as the settings window edits it: `EditTemplate`, its buttons with what each
  gesture does as the template writes it. `changes` compares the one that was opened with the draft and
  gives the list of `Change`s, which is what goes to the file: never the whole template.
- **DTOs** (`RenderState`) for the UI, and reusable **fakes** behind the `testing` feature.
- **`theme_css`**: the one CSS spelling of each token value and its custom property name
  (`--plinth-<path with dashes>`), written from the parsed numbers.

The heart is `press`. Before anything is sent, it refuses a press made on a view that is no
longer on screen (`StaleView`) or on a component that is not in it (`NotVisible`, through
`Template::visible`), and a gesture the component does not have (`NoGesture`). Then it refuses
a press the lock blocks, as the component's `lock_rule_for` the gesture says (`LockEngaged`),
whatever its action, so a key the lock blocks sends nothing; the order stays `StaleView`,
`NotVisible`, `NoGesture`, the lock, the edge. Then it compiles the action, with that rule,
to a `Plan`, with no clock and without changing anything: a `Game` action resolves via `GameKeybindProvider` and a literal `Keys` action through
`KeyBinding::from_macro`, both to timed `Emit` batches (a bare key's tap is one batch and its
held stroke two, `hold` apart; a chord with modifiers is four, `MODIFIER_SETTLE` apart: the
modifiers down, the key down, the key up after its `hold` or `MODIFIER_SETTLE` for a tap, and the
modifiers up in reverse; each stroke starts `gap` after the one before ends); a `Sequence` is
its steps in order, each key or game step `MACRO_STROKE_GAP` after the one right before it ends, a
`Wait` adding its time instead of that gap and an `App` step an `Apply` with the button's rule at
the time it is reached, keeping the gap; every game step is resolved and every `App` step tried
in order on one copy of the state before the plan is returned, so a press with one that does not
go through sends nothing, and a plan that would end after `MAX_PLAN` with the real keys fails to
compile (`PressTooSlow`); an `App` action is tried with
the rule on a copy of the `RuntimeState`, so the lock or an edge refuses it with the exact
`Refusal`, and becomes one `Apply` that carries its rule. A game action with no key (`ActionNotBound`) or a refused app action fails to
compile, so nothing is sent. `run_plan` then sends each `Emit` via `InputSender` and applies each
`Apply` to the `RuntimeState`, waiting via `Clock` only the difference between two times, never a
wait of zero. Each step does exactly one thing: a panel step never reaches the input layer, a key
step never touches state. A button may combine both kinds of step. No key is left down: a
`KeyTracker` follows the keys `run_plan` has sent down, and if an operation fails halfway, the ups
of the keys still down go out in one batch, the last one down first, before the original error is
returned (if that batch fails too, the original error still wins).

A plan's `on_success` follows its steps: it runs only if every step went through (a failed send
leaves the state as it was), its navigation sets the transition of the answer, and it never holds
`Quit`. It is where a folder's `after_press` goes: after a press on a `Game` or `Keys` button, or a `Sequence` with no `App` step, of
the page of a folder on screen, `press` adds `Navigate(Back)` for `close` (the folder closes) or
`Navigate(Home)` for `home` (back to the root), and nothing for `stay`. A button in the sidebar
never closes a folder, nor does an app button, and with the lock on the keys go out and the view
stays: `on_success` is applied with `LockRule::Blocks`.

### `plinth-infra` — adapters (the only code that touches the world)
- `input_uinput` — `evdev::uinput::VirtualDevice` → `InputSender` impl.
- `keybinds_sc` — the **only** module that knows about Star Citizen: parses the keybind XML and
  resolves action→key → `GameKeybindProvider` impl.
- `template_fs` — loads YAML (with a strict reader that rejects a repeated key anywhere) +
  validates against a **JSON Schema** + a mapper that applies the action catalog and the theme
  catalog.
- `template_edit` — opens a template to edit it (`open`), and gives its text with some changes (`edited`).
  `template_change` says what each `Change` is in the file, as edits of one field or one item, and does
  them on its value; `template_text` does the same edits on the text, cutting where `saphyr-parser` says
  each piece starts and ends, so the comments, the order and the way the rest is written stay. The text
  that comes out is read again, and has to give the same value: if it does not, nothing is written. A copy of
  a button (`Change::Copy`) is made of what the text has, before anything else changes, so it has all of it,
  what the window does not show too. A template with anchors or aliases is only read. `TemplateDir::write`
  writes it apart and renames it.
- `template_head` — `head_of`, what a template says of itself, the game, read from its text alone: one that
  does not load has it too.
- `image_check` — `describe` reads an image's `ImageFacts` from its header without decoding it,
  and refuses only bytes it cannot describe (in no format Plinth reads, or breaking its format's
  rules). `template_fs` reads each image with the safe read of `TemplateAssets`, describes it and
  asks `ImagePolicy` for every use of it.
- `image_rate` — `slowed` gives an animated GIF, APNG or WebP at about ten frames a second: its own file
  without the frames nothing painted after them needs. It walks the container and decodes no pixel, and an
  image that cannot be slowed, or breaks a rule of its format, gives `None`. It is nearly as heavy as the
  image, so the panel makes it and sends it, as `<id>-balanced` next to `<id>-still`, only while **Moving
  pictures** is Balanced: a template that comes up then brings it with its images. `set_moving_pictures` tells
  the UI with `panel-readings`, which asks for the view and not for the images, and the UI picks which it
  paints (`paintedImages`). Then, with Balanced, `slow_pictures` makes them with the panel let go, and leaves
  out those that come late, when the template or the choice is another one; once they are there
  `panel-changed` asks for the images again, and until then the UI paints the ones it had. Those of the
  editor, and a picture just chosen, only say that they move; its small panel asks for the still ones
  (`still_pictures`) or the slowed ones (`slowed_pictures`) when it draws them, each once (`useCopies`,
  `paintedEditorImages`). Until a slowed one comes it paints the picture; until a still one does, nothing, since
  whoever chose so is to see nothing move.
- `design_tokens` — embeds `design/tokens.json` and reads its DTCG subset into the
  `ThemeCatalog`; `theme_scalars` parses a template's theme values, one strict format per kind.
- `cursor` — `WindowsCursorKeeper` → `CursorKeeper` impl, on Windows only. Its own thread,
  `plinth-cursor-watch`, reads the pointer every 16 ms (`GetCursorPos`) and the panel window's
  rectangle (`GetWindowRect`), and `CursorMemory` remembers the last position **outside that
  rectangle**, its right and bottom edges counting as outside. Watching the window rather than
  the display keeps it right when the panel shares the game's display. `restore` puts the pointer
  there (`SetCursorPos`), if there is one. The panel's `HWND` exists only after the panel is
  built, so the composition root hands the keeper an `Arc<AtomicIsize>` it fills once the window
  is up; while it is 0 nothing is remembered. A position may lag the mouse by up to 16 ms.
- `window_guard` — keeps the windows of other applications off the panel, on Windows only, with the
  condition of the mouse (`mouse_guard::guard_rect`). Its own thread, `plinth-window-guard`, looks every
  250 ms: with nothing to guard it lists no window, and it never takes the panel's lock. The decisions are
  pure: which display a window is on (`display_of`: the one it covers most of), whether it may be moved
  (`movable`), when (`Looks`: at the second look in a row that finds it there) and where it goes
  (`landing`). `Looks` also counts: a window that stays is asked three times, until it leaves or the
  displays change, and one that comes back on its own is moved three times in a minute and then left for
  another; one that the user drops there always leaves. Dialogs move if they have a title, those of the
  Explorer too, which `front_app` takes for the shell (`of_an_application`). With a game that has the
  display for itself (`SHQueryUserNotificationState`) there is no look, and no try is used. Before each
  move the switch, the panel, the displays and `Pause` are asked again, and a change starts the looks over.
  `Pause` says when the windows are left alone: for `QUIET`, 4 s, after the displays change or can be seen
  again, so that Windows puts its own back first, and for as long as they are off or the session is locked.
  `plinth-tauri` tells it, from the notices of `DisplayWatcher` (before the panel follows them) and of
  `ScreenWatcher`; a list of displays that is not that of the look before starts the wait too, without a
  notice. Displays that were on already, as Windows says when Plinth starts, are not waited for. A window
  that left with another size than it was asked, as one may at another scale, is placed once more at the
  next look. A maximized or snapped window goes by its normal place (`SetWindowPlacement`), so that
  restoring it does not bring it back, and is put again behind the window it was behind. That has to be
  waited for, since without waiting (`WPF_ASYNCWINDOWPLACEMENT`) a maximized window is activated: a thread
  of its own does it, one for each window at a time, so a program that hangs stops only that one. If by the
  time it answers the window has to stay, no other order is given; the one Windows already has cannot be
  taken back, and may leave it on the main display with its normal size. Every
  other move waits for nobody and takes neither the focus nor a place in front (`SWP_ASYNCWINDOWPOS`,
  `SWP_NOACTIVATE`, `SWP_NOZORDER`); what Windows answers is not looked at, only where the window is at
  the next look. It sends no key, installs no hook and opens no other process but to ask its name.
- `data_dir` — `DataDir`, the folder one Plinth keeps its things in: `prefs.json`, `launchers.json`,
  `devices.json`, `plugins.json` and `templates/`, with where an import is prepared, where the webview keeps its data and the name
  of the mutex. `DataDir::user` is `dirs::config_dir()/plinth`; `DataDir::test` is the folder of a
  test, which has all of them of its own. The composition root gets one and manages it; every other
  adapter is told which (`FsConfigStore::in_dir`, `TemplateDir::user_in`, `launchers_path`), and
  nothing else asks the system for its folders.
- `instance` — the `SingleInstance` adapters. `NamedMutexInstance`, on Windows only, creates the
  named mutex `Local\Plinth.SingleInstance` (`CreateMutexW`; `Local\` keeps it to the user's
  session) and finds another Plinth when it already existed (`ERROR_ALREADY_EXISTS`).
  `LockFileInstance`, used on macOS and Linux, takes an exclusive lock (`File::try_lock`) on
  `plinth.lock` in the data folder. Dropping the lock lets the mutex or the file go, and
  the system lets it go when the process ends.
- `readings` — `WindowsReadings` → `SystemReadings` impl, on Windows only: `local_time` with
  `GetLocalTime`, its `SYSTEMTIME` turned into a `LocalTime` by `local_time_of`, which refuses a
  field out of its range.
- `record` — `Record`, the file a test build writes down what it would do in, whole lines at once:
  an `InputSender` (`key <code> down`), and `RecordedLaunchers`, which shows the same buttons as
  the `TableLaunchers` inside and only notes the one opened (`open <name>`).
- `key_state_windows` — `WindowsKeyState` → `KeyStateReader` impl, on Windows only:
  `GetAsyncKeyState` on the virtual key `win_keys::key_read` gives for the scancode: for the main
  block (evdev codes 1 to 88), the one `MapVirtualKeyW(…, MAPVK_VSC_TO_VK)` gives by the layout
  in use, and the left shift, ctrl and alt read as their generic key, down while either side is;
  for the numpad, the locks, the right shift and every key past the main block, its own fixed
  virtual key (`VK_UP`), and for a numpad digit or its dot also the navigation key it is with Num
  Lock off, down while either is. A code `win_keys` has no row for reads down.
- `win_keys` — the table of how each evdev scancode is sent and read on Windows, plain Rust with
  no Win32 call, so its tests run on every platform: `win_key` gives a code's Set-1 scancode,
  whether it is E0-prefixed (sent with `KEYEVENTF_EXTENDEDKEY`; without it Windows takes an
  arrow for the numpad key with the same scancode, and a media key for a letter), its fixed
  virtual key, if it has one, and the one a numpad digit is with Num Lock off; `scan_event` is what
  `input_windows` hands `SendInput` for one event, and `key_read` how `key_state_windows` reads
  a key. Codes 1 to 88 are numerically the Set-1 scancodes and go unchanged; a code without a
  row is an `InputError`. Every name of `key_names::KEY_NAMES` has a row, and a test holds it.
  `key_state::NullKeyState`, every key down, is the reader of the other platforms.
- `launchers` — reads `launchers.json`, next to `prefs.json` (`read_launchers`: `None` without
  the file, an error for a file that is not valid), classifies each `target` as a link (it starts
  with a scheme) or a program (`LaunchTarget`), and `TableLaunchers`, the `Launchers` impl over
  the entries, with the function that opens a target and the one that says whether it is
  there injected. `is_available_with` is that rule, pure, with the file and registry checks
  injected: a program path if the file exists, a bare program name always, an `http`/`https`
  link always, another scheme (in lower case) if it is registered. `platform_launchers` gives
  the platform's: on Windows `launch_windows`, `ShellExecuteExW` with the verb `open`,
  `SW_SHOWNORMAL` and `SEE_MASK_FLAG_NO_UI` (no error dialog of Windows), and
  `scheme_registered`, `HKEY_CLASSES_ROOT\<scheme>` with the value `URL Protocol`; elsewhere
  opening only logs and every scheme counts as registered. Files are checked with
  `Path::exists` everywhere.
- `language` — `ui_languages`, the languages of the user interface, the preferred first, as the
  system names them: on Windows `GetUserPreferredUILanguages` with `MUI_LANGUAGE_NAME` (a list
  of nul-ended names that ends with an empty one); elsewhere the `LANG` variable, through the
  pure `languages_from_lang` (`es_ES.UTF-8` is `es-ES`; `C`, `POSIX` or nothing is none). The
  composition root reads them once, at start, turns each into a `LanguageTag` with
  `from_system` and gives them to the panel (`Panel::set_languages`), which shows every template
  in the languages it takes for them before `shown`; `set_languages`, `set_own_language` and `set_launchers`
  recompute what is on screen with `refresh_shown`, which keeps the lock, the side, the view and
  what the buttons keep running; the lock goes off if nobody could take it off any more
  (`usecases::can_unlock`), as when a template is saved.
- `plugins` — `WasmWidgets`, the `Widgets` impl: each widget is a folder of `plugins/`, next to the
  templates Plinth brings, read once as it starts. `manifest` reads its card whole and refuses a field it
  does not know, `look_svg` checks each drawing, and `wasm` is the cage of its brain. `settings` is `FsPluginStore`, the
  `PluginStore` of `plugins.json`. See [Widgets](#widgets).
- `streamdeck` — Stream Deck profiles, a foreign format: `read_profile` reads the ZIP of a
  `.streamDeckProfile` within limits (64 MiB, 4096 entries, 16 MiB an entry, 1 MiB a manifest,
  no path outside its folder, `__MACOSX/` and `.DS_Store` skipped); `translate` makes the YAML
  of a template, with `serde_yaml_ng`, and a note for each key left out or changed, a typed
  `NoteReason` whose `Display` is the English of `import-report.json`. `words` has what Plinth adds
  to the template, in each language. Writes nothing. `testing::ProfileBuilder` makes the profiles of the tests.
- `config_fs`, `clock`, `window_placement` (no-op on Linux).

### `plinth-tauri` (binary)
Composition root: wires the concrete adapters into the use cases and exposes thin
`#[tauri::command]` handlers (deserialize → use case → serialize). The React UI lives beyond the
boundary and **only sends intent, never keys**.
- `window` — the borderless, always-on-top panel window that is never activated
  (`WS_EX_NOACTIVATE` on Windows); where it goes on the chosen display, as the 900×300 window or
  the whole display, in physical pixels (`placement`); the size the panel has there in logical
  pixels, which every template is checked against (`panel_size`); and the `Plinth settings`
  window, the same UI on `#settings`, which opens at 1040×660, cut to the work area of its display
  when that is smaller (`settings_size`). It grows both ways with what the section in sight and its
  dialogs need: the page measures it (`neededSize`) and asks for it once nothing is left to come from Rust,
  nor to be written (`useWindowFitsContent`, `fit_settings_window`). It never gets smaller by itself, keeps its
  middle and stays in the work area of the display it is on, in the scale of that one (`grown_size`,
  `grown_corner`); one the user gave another size, or maximized, stays as it is. A page that asks for more
  width than there is is told how much there is, and asks again for the height it needs with it (`narrower`). It
  is shown once its page has asked, or after a second. The lists scroll, and ask for nothing. In the
  buttons the card has a width of its own and the template in small takes the rest, with the shape of the real panel;
  it says in `data-least` how wide it has to be for no cell of it to be under 24 px (`leastSize`). Restored, or on
  another display, it may have more room: the page is told with `settings-room` and asks again (`Place`); while the
  user drags it, it stays as it is, and the page is told once it is let go of. The size that another scale leaves it with is not of the user (`SizeGiven::rescaled`),
  and a page that is closed asks for nothing in the next window (`SizeGiven::ask`).
- `applications` — the panel follows the application in use. A thread, `plinth-front-app`, looks at
  what is in front every 100 ms; Windows tells nobody that a program closed behind the taskbar, so
  it is asked instead of waited for. When the application in use changes, `settle_panel` puts its
  template on the panel with `Panel::show_for_display`, which saves nothing, or the user's when
  none is wanted; `Panel::is_for_app` says which of the two it is. It takes its turn with the
  changes of the displays (`displays::in_turn`), never on the main thread, and a locked panel keeps
  its template until it is unlocked. A template picked by hand, in the tray or in the settings,
  goes through `pick_on`: with the application's own on the panel it is not put there but asked
  about (`AppFollow::ask`), and the panel hears of the question, and of its end, with
  `template-question`. An answer to an older one does nothing. What the user changes to is kept for
  that run of the program, never saved. `Panel::show_for_app` keeps how each template was left
  (`RuntimeState::at_rest`: its place and its two-state buttons, nothing that ran) and gives it back.
  It forgets all of it when the display the panel is on goes (`Panel::follow_monitor`) or its size
  changes. Until the panel asks for the view of the template that came up, a press was made on the
  one before and sends nothing (`Panel::is_seen`); a reading asks only for the template it shows, so
  it does not count. The commands of the settings' **Applications** are here
  too: each reads the file again, changes it, writes it and only then settles the panel, and a
  file that is not valid is told and never written over.
- `editor` — `open_editor`, `check_edit` and `save_edit`, for the section `Buttons` of the settings. The page
  keeps the draft (`ui/src/store/editorStore.ts`) and Rust judges it: `check` writes it in memory over the text
  that was read, loads it, checks that it fits the panel and that it says what the draft does. Saving does the
  same in turn with the changes of the displays, refuses a file that is not as it was read, looking at it for the last
  time with what is new already written apart (`TemplateDir::write_over`), writes it and gives
  it to the panel with `Panel::put_edited`, which stays on its page, with its folders and its lock. If no
  button for the lock can be got to any more (`usecases::can_unlock`, which goes from the view on screen wherever
  the lock lets a swipe or a button lead) the panel is unlocked, since nobody could do it: that of this computer
  and that of each device with it, each with its own lock. What the lock kept waiting comes then
  (`save_and_catch_up`, `catch_up_apart`), first the displays and then the application in use, on every panel.
  The page names the text it opened by a number (`OpenedTemplates`).
  How a button looks, and each of its states, is in the draft as the template writes it (`Look`); its icon,
  its tone, its colours and whether its name is seen are changed, and a draft whose look is not the one that would
  be written is refused. `look_edit` gives the colours of each button and state of a draft and what of them reads
  badly, and how many rows, columns and buttons of the sidebar fit, with the theme of the draft
  and over the picture it has behind the whole panel, if any: the page works out none of it. The values
  over the theme are those of the text the draft is made of, which are kept already read. The page has the pictures by
  their name, and gets the icons Plinth brings 96 at a time (`find_icons`, over `icon_library::search`).
  What a template changes of the looks of its widgets is of the draft too (`EditTemplate::widget_looks`), though it is in
  the `widget.yaml` of each: a part is a `Change::WidgetPart`, and `widget_yaml::with_part` writes it there and leaves every
  other byte as it was. So the text of a template is several, `Texts`, and it is those that are read (`Revision`), compared,
  written and kept to undo. `TemplateDir::write_over` writes all apart, with a copy of what each widget said; looks at all of them for the
  last time, also at one that was not going to change; and puts the widgets in their place and then the template. If one
  cannot be, those before it are put back; and if that cannot be either, `EditError::HalfSaved` says which one is new, and the same
  draft can be saved again (`OpenedTemplates::half_saved`). A file that cannot be read, or not changed piece by piece, is
  never written: `why_by_hand` says why in the card of the widget. Nor is any of a template with more than 1 MiB of them, which is
  what the 16 it can use have at the most: none is opened, and they are copied as they are. What is apart of a widget has a name that is only of Plinth:
  what a cut leaves, of an image of it too, is not copied, and the next save that is done takes it away (`clear_apart`).
  A draft says too which text it is made of, its `base`: what the page does not know of a button (its other
  languages, its comments) is only there. Undoing what was saved goes back to a draft of an earlier
  text, and it is that one that is changed and written over the one there is, so what was taken away comes back
  as it was written. Those texts are kept while only Plinth writes the file, up to 16 MiB of them and without
  their pictures, which stay in the folder; a draft of one that is not there is not saved
  (`EditError::OriginalGone`), and a file changed by somebody else leaves nothing to undo.
  While the page has changes that are not saved (`editor_unsaved`), closing its window, quitting and a pick in the
  tray do nothing but ask (`asks_first`, `settings-close-asked`), and the page answers with `close_settings`.
  One of Plinth is never written: `save_on` makes a copy (`TemplateDir::copy_read`, apart and renamed: what the draft has of a widget goes over whatever is in its file by then), gives
  it to the applications that had the original (`AppFollow::rename_template`) and then to the panel
  (`Panel::take_copy`), in that order and in one turn; if `applications.json` cannot be written, the copy stays.
  A picture put in one of the user's that is a file alone, or a part of a look of a widget, makes a folder of it in the same way (`become_folder`),
  once they say yes to its name. If `applications.json` or `prefs.json` cannot be written, its file stays for whoever
  still names it. Its title stays, written in it if it had none, but its key is another one: what waited for the save goes on
  with the key it has by then (`KeyNow`).
- `library` — what the section `Templates` of the settings does with whole templates: files, and at once,
  apart from the draft of `editor`. `duplicate_on` copies one of those listed with `TemplateDir::copy_from`, in
  turn with the changes of the displays, and touches neither the panel nor the applications. `create_on` does it
  too, with another title, or with the text `plinth_infra::blank_template` gives; `create_template` then picks
  the new one as `set_template` does, in a turn of its own, and says what came of it (`CreatedDto`): one that
  cannot be on the panel stays made. `delete_template` has three steps (`delete_in_turns`): `to_delete` looks at
  it in a turn; without the turn or any lock, `Bin::put` takes it to the Recycle Bin, since Windows may ask the
  user there; and once it is gone, in another turn, `forget_on` takes it from the applications, from `AppFollow`
  and from the panel, and `displays::follow_now` puts the one that comes if it was there. What is not gone is not
  forgotten. `WindowsBin` (`plinth_infra::recycle_bin`) is an `IFileOperation` on a thread of its own, whose
  `PreDeleteItem` refuses what Windows would destroy instead of recycling: the answer is `noBin`, and the window
  asks again before it sends `for_good`, which is `TemplateDir::remove`: a rename to `.x.deleting`, which fails
  whole if something is open, and then the delete. What fails once the settings are closed is told
  as what fails in the tray (`untold_error`, `tray::tell_failure`): on the panel or, with it off, in the settings, which open. Elsewhere the bin is the folder `deleted` of the data
  (`FolderBin`). The rest asks for
  what the tray does; the dialog of the import belongs to the settings, which are always on top, so it opens
  over them (`import::start_import_over_settings`).
- `visibility` — while nobody can see the panel, its webview is hidden (`Webview::hide`, not the
  window), which stops everything that moves in it; the keys, the loops and the events to the page
  go on. `Visibility` keeps the reasons and `settle` applies the last word, one at a time and on a
  thread of its own. `show` and `hide` only queue their work and a failure does not come back, so every
  notice that finds the panel seen shows it again. Without notices the panel is always drawn. That the
  displays are off or the session locked is told to the window guard's `Pause` too; that the panel is
  minimized is not, nor that the user took it off this computer (`TurnedOff`).
- The panel off this computer (`Panel::set_on_screen`, `panel_on_screen` in `prefs.json`): its window is made
  and placed as always, and hidden. `set_panel_on_screen` takes its turn (`displays::in_turn`), lets go of what
  runs and takes the lock off, whose button is no longer in sight, with the panel taken, and then, with it let
  go, `displays::follow_switch` puts the menu of the tray again and moves the window. Back, the
  displays and the application in use are followed first, so it is seen in its place and with its template.
  Everything that shows the window asks the switch before (`displays::show_if_on_screen`). It is hidden and shown
  by its `HWND`, not with Tauri: its `show` would give it the focus. Meanwhile no press starts anything, no
  application is followed, a pick is never asked about, a template that is made, saved or deleted changes the one
  it will have and does not show it, the list of the templates says so (`panelOff`), and the guards of the mouse and of the windows are off
  without their choices changing (`Panel::mouse_guard_switch`, `Panel::window_guard_switch`), since a hidden window
  keeps its rectangle. The pointer's keeper needs no switch: it moves the pointer only after a touch, and still
  remembers no place inside that rectangle, so the first touch once it is back does not leave it on the panel.
- `commands` — `render_state`, `template_images`, `press` (a component, the key of the view it
  was seen on, from a finger `touch`, and for a long press, a double tap or the pointer going
  down on a button that repeats `gesture`: `longPress`, `doubleTap` or `down`; a tap sends
  none), `release_press` (the pointer that went down on a button that repeats lifted, left it
  or was cancelled: its repeat stops), `touch_ended` (the last finger left the panel),
  `navigate` (an intent, such as the next page) and `startup_errors` (what did not load at start,
  once: the last template, then `launchers.json`; the UI asks as it starts, since nothing could
  tell it then, and shows one card after another; what the tray tries later, or was not all deleted, is told with
  `template-error`, to the one window that shows it: each listens with its own label, since one that listens for
  any hears what is told to another. With the panel off this computer that is Plinth settings, which open, and
  ask for all that Rust kept, `tray::tell_failure`. What fails at start with it off waits for them, and does not open
  them: the hidden panel asks and is given nothing, `commands::errors_for`) for the panel, and
  `list_displays`, `display_settings`, `set_display_settings`, `set_key_size`, `set_layout`,
  `set_motion`, `set_moving_pictures`, `set_keep_mouse_off`, `set_keep_windows_off`, `set_panel_on_screen`,
  `set_sidebar_side`,
  `list_templates` and
  `set_template` for
  the settings: the only calls the UI can make. `list_templates` gives the groups and the marks of
  the tray's menu (`tray::template_menu_entries`), and of each template its game, the applications that use it
  and why it cannot be on the panel, and `set_template` does what a pick there does, but
  answers why it was refused instead of telling the panel, and never waits for the main thread
  while it holds the panel. `set_display_settings` refuses a display the template on screen does
  not fit; the others are never refused for the template (a name the UI never sends is an
  error). They all answer with the settings as saved, with the key size in use next to the one
  chosen (`key_in_use`), the ones that fit (`keys_that_fit`) and whether the template sets its
  own (`template_sets_keys`), and with where the panel really is (`placed`, from
  `displays::PanelPlace`): the window on the main display while the saved one is missing or no
  template fits it. They carry the panel's size too, for the
  small panel of the window: the same `PanelScreen` the panel draws, scaled down and `inert`, which
  asks for `render_state` and `template_images` and never moves. The settings window reads them again on
  `panel-changed` and on `settings-changed`, which the `press` command sends when a press
  changed the mouse guard or the side, and `displays::on_displays_changed` whenever the displays
  change, whatever the panel did then, so the map follows them, and the tray when it reads the
  templates again; listening is all its capability
  (`capabilities/settings.json`) allows it. A `press` or a `navigate` that fails answers
  only the reason, in words for the user (`chrome could not be opened: …`, `Windows did not
  accept the key: …`), and the UI adds what did not work, on the error strip over the page. What
  the lock, the edge of the pages or a view that has gone refuses is no error.
- `press_gate` — `PressGate`, which the `press` command asks before it takes the panel's lock. A
  press holds that lock until its last key is sent, up to 3 seconds with `steps`, so a press made
  meanwhile would wait for it and send its keys late. While a press on a button that blocks the
  others (`block_other_presses`, true by default) runs, the gate drops any other press at once:
  it sends nothing and the command answers `null`, so the UI keeps its view. It is an atomic
  flag outside the lock because the press it must answer is the one that cannot take the lock;
  a guard opens it when the press ends, also if it panics. A press on a button with
  `block_other_presses: false` leaves it open, and a press made meanwhile waits for the lock as
  before. `navigate` does not ask it: a swipe waits. `release_press` never asks it either: it
  waits for the lock, so the end of a repeat is never dropped by a long press and the repeat
  never goes on sending. Both commands go through `answer_button`, which says which way each
  takes.
- `panels` — the panels of the devices (`Panels`, a map of `DevicePanel`), each with its own panel,
  gate, `Background` and `changed`, which is told what changed in it (`Changed`). None is made yet.
  The panel of this computer is apart, the `Mutex<AppPanel>` that Tauri manages, and `tell_screen`
  turns its `Changed` into its events. **Two panels are never taken at once**: `Panels::all` answers a
  copy, with the map let go, and `Panels::each` goes over that of this computer and then the others.
  The order of the locks is the turn of the displays (`displays::in_turn`), `AppFollow`, one panel,
  and the `KeyHub`. Nothing else is taken with the turn of `devices.json` (`KeptDevices::turn`), which
  whoever has a panel may take.
- `device_fit` — how a template goes on the screen of a device: the largest size from 100 to 75 hundredths at which
  it fits, all of them asked, since the buttons of the sidebar do not get smaller with the rest and one that fits at
  76 may not at 75. `Fit` is that size and the `Room` it leaves, a row for a screen taller than wide; `turns` says
  which ways of holding it a template fits. `Panel::show_in` takes a `Fit`: everything put on that panel later is
  checked in the same room, `RenderView.sidebarSide` is `top` or `bottom` in a row, and the theme it sends has
  `size.touch-target.min` raised. Why it does not fit is said with `TemplateRefusal::reason_on_a_device`, which does
  not say that the page is next to the sidebar. In the UI, `DeviceFrame` draws the view of a device at its size, or says why there is none.
- **Each panel has its template.** That of a device is in its `DevicePrefs`, in `devices.json`, which
  its panel reads and keeps through a `DeviceConfig`; with none chosen it is the one Plinth starts with.
  - It stays with it in a game unless it `follows_apps`, off at first. `applications::settle_all` puts the
    panel of this computer up to date and then, with it and `AppFollow` let go, each device that follows
    (`panels::settle_device`): it has the template of the application (`AppFollow::owner`), whatever was
    picked by hand on this computer, and with none its own. A locked one, or one where it does not load or
    fit, stays with its own. The tray and the question are of the panel of this computer alone.
  - What is saved in the editor goes, after the panel of this computer, to every device that has it on its
    panel. One that changes its key, a copy that takes the place of one of Plinth or a file that becomes a
    folder, changes in `devices.json` (`KeptDevices::rename_template`) and in every panel that is connected,
    also one with that of a game on it. If `devices.json` cannot be read, the file stays and it is said.
  - The language and the launchers go to every panel, and none stops what it runs. `Reload templates` does
    in the devices what it does in the panel of this computer: the one on screen is not loaded again.
  - Deleting a template looks only at this computer for now: a device with it keeps its key.
- The panel lets go of what it holds: `Panel::release_all` before another template goes on
  screen (`put_template`, from a switch or a change of display), and, on Tauri's
  `RunEvent::Exit`, `release_on_exit`, which waits for a running press to end. The exit does it with
  every panel, and after each one calls `KeyHub::gone` (`leave`), for a key the system refused to let
  go. A Plinth killed without its exit leaves a held key down.
- `background` — `ThreadBackground`, the app's `Background`: one thread per loop or repeat
  (`plinth-loop-<id>`), each with its own `HubSender` of its panel. A round sends
  the job's plan with `send_plan_until`, whose every wait, inside the round, is a `recv_timeout`
  on the thread's stop channel; between rounds the thread waits on it too, until the next start,
  `every` after the planned start of the round before, so a late wake-up does not add up, or at
  once if the round took longer. `stop` and `start` only signal, and the signal cuts any wait: a
  round stopped halfway lets go of what it holds through its `KeyTracker` (a held key, then its
  modifiers, in one batch) and sends nothing more, so a stop, the lock, another template or the exit leave no key down and take no
  longer than one send. A send that fails ends the loop: `send_plan_until`
  lets go of what that round put down, and the thread, which never takes the panel, sends the
  id down a failure channel and wakes the watcher. `stop_all` signals every loop and waits for
  their threads, at most `STOP_ALL_WAIT` (1 s); `release_on_exit` calls it after
  `Panel::release_all`, with the panel let go.
- The thread `plinth-held-keys` watches the held keys and the failed loops of every panel, one after
  the other (`look_at_all`): it sleeps (`park`) until a press leaves a
  key held on a button that stops on its key (`Panel::press` calls the waker the composition
  root set with `Panel::set_held_waker`, which unparks it), then every `WATCH_EVERY` (50 ms)
  calls `watch_once`: it takes the panel's lock, calls `Panel::check_held` and, with the lock let
  go, emits `panel-changed` if a hold was forgotten, so the UI asks for the view again. It goes
  back to sleep when nothing is left to watch. The reader is `Panel::set_key_state`'s, the
  platform's; a press that holds the lock for up to 3 seconds delays the next look. Before each
  look, `Watching::failed` drains the failure channel of `ThreadBackground`, which unparks the
  thread, and in `forget_loops` `Panel::loop_failed` forgets each loop or repeat, and `panel-changed` goes out once if one was
  shown as running. `Watching` keeps one failure channel per panel, since two may loop the same
  button. With devices, a panel that a press has is left for the next look
  (`Panels::is_for_later`), so it does not keep the others waiting; the reading thread does the same.
- `readings` — the thread `plinth-readings`, started with `plinth-held-keys`, reads what the
  buttons show: every `READ_EVERY` (100 ms), always, `read_once` takes the panel's lock, calls
  `Panel::read_due` and, with the lock let go, emits `panel-readings` if what a button shows
  changed; the UI asks for the view again, without the images. `Panel::read_due` asks its
  `Schedule` which buttons of the view on screen (its page and the sidebar) are due, each every
  its `Show::every` (a button that comes on screen is due at once), and hands them to
  `read_sources` with the reader `Panel::set_readings` set, the platform's. A new template
  clears the `Schedule`; new launchers or languages keep the readings of the buttons that stay.
  It never calls the `InputSender`. It goes over every panel (`read_all`), and they read through one
  `RoundReadings`, which asks the system for each thing once a round: the CPU load is measured since
  the time before, so a second panel that asked would measure nothing.
- The panel keeps the template as it was loaded (`full_template`) and the one it shows
  (`template`, `Template::shown` with its `Launchers`). It prunes when a template goes on screen
  and when the launchers change (`Panel::set_launchers`, at startup and with `Reload
  templates`), never otherwise. The panel opens on the pruned template's `home`. New launchers
  keep the lock, the sidebar side and what the buttons run, and the view; they go home if any
  view of the navigation is gone: the one on screen, the page of each folder open under it, or
  the page of the root under them, so the state never points at a page that is not there. If the
  lock cannot be got to from there it goes off, so the launchers are read again in one place
  (`tray::read_launchers_again`, for `Reload templates` and for an import), which then puts up to date the tray,
  the settings and what the lock kept waiting. The
  fit checks always go on
  `full_template`, so a template that fits keeps fitting whatever launchers show. They ask for
  `Small` keys, whatever the user chose: the key size refuses no template and no display.
  `Panel::key_in_use` is the one the panel draws with: `Small` with `Fill screen`, which sizes
  the keys itself, and with `Fixed keys` the largest up to the chosen one (`Panel::key_size`)
  that `full_template` fits. It is worked out each time and never saved, so the chosen one comes
  back where it fits.
- `templates` + `tray` — read the built-in templates installed next to the executable and the
  user's in `%APPDATA%\plinth\templates` (written only by an import the user accepts, and only
  when they pick it), pick the startup template (the last one, or the default one and why the last
  did not open, `StartupTemplate::refused`; one that is only too large for the panel is not told
  while its display is away), and list both groups in the tray's `Templates`
  submenu, which switches templates, imports a Stream Deck profile, reads both folders again and
  opens the user's.
- `import` — imports a Stream Deck profile: `prepare_import` reads and translates it
  (`plinth_infra::streamdeck`), writes the template to a work folder (`DataDir::import_dir`) and
  checks it there with the loader; `finish_import` writes it to the folder the user picks, to a
  hidden folder first and then renamed, never over one that exists, with `import-report.json`;
  `cancel_import` deletes the work folder. `prepare` is the window's: a profile with nothing
  to import is `ImportReady::ReportOnly`, its notes and report with no work folder, which
  `save_report_with` writes only to the file the user picks in a Save As dialog. The dialogs
  are `RfdPicker`'s (`rfd`), behind the `ProfilePicker` trait: made on the main thread and
  waited for on a blocking task. The `import` window (`#import`) shows the summary
  (`import_summary`) and answers with `import_accept`, `import_save_report` (a profile with
  nothing to import) or `import_cancel`; closing it cancels. The pages are split for the key
  size chosen with `Fixed keys` and for `Small` keys with `Fill screen` (`import_key`).
  Templates are checked against the panel's size; at start, a saved display on which no template
  fits gives way to the window on the primary display.
- `test_mode` — only with the Cargo feature `test-mode`, which the installer never asks for: the
  one place that reads `PLINTH_TEST_DIR`, the folder of the test (`DataDir::test`). Without a
  valid one the program says why and ends with code 2, before anything of the user's is read. With
  `PLINTH_TEST_RECORD`, a file, the keys and the launchers are written down there (`record`, in
  `plinth-infra`) and neither sent nor opened: `commands::Outputs` decides it in one place, for
  the panel, its loops and `launchers.json` read again, and the keyboard is not read back, since
  a key only written down is never down. With `PLINTH_TEST_SETTINGS=1`, `Plinth settings` opens as
  it starts, and a line of its standard input picks an item of the tray's menu (`pick <id>`) or asks
  which templates it lists (`menu`), since no test can reach the tray. `PLINTH_TEST_DISPLAYS` gives the
  window guard two displays made up on the only one there is. `PLINTH_TEST_SCRIPT` is a file
  that each page runs before anything of its own, for a measure of the panel with something changed. What the guard hears and does is written in
  `windows-off.log`, in the folder of the test: a line each, after the milliseconds since Plinth started, with
  the class and the program of each window moved, from where and to where, and never its title. It closes, as Quit does, when its standard input ends: whoever starts it holds the pipe, so it
  never outlives a test cut short. Its tray icon says `Plinth (test)`.
- Packaged as an NSIS installer (`pnpm --dir ui release`), with `LICENSE`,
  `THIRD-PARTY-NOTICES.md` and the built-in templates (`templates`) next to the executable. Its
  uninstaller deletes `%APPDATA%\plinth` only with `Delete the application data` ticked, which
  Tauri offers for its own folders, and never when an installer runs it
  (`windows/hooks.nsh`): ticked and with the folder still there, it says so. Of a link it deletes only the link, which is why it does not use
  `RMDir /r`.

## Languages

English is the base: the code, the documents, the log and the reports of an import are only in it.
What a person reads on screen is in the language of Plinth.

- **One rule chooses.** `choose`, in `plinth-domain`, takes the languages a person prefers and those
  somebody declares, and gives the one to use: the exact one, the same without its region or its
  script, or another variant of the same language, never in another script. Plinth uses it for itself,
  and a template with its texts by language for all of them.
- **The core knows no language of Plinth.** Which ones it speaks (`UiLanguage`) and every translated
  text live in `plinth-tauri` and in the interface; `scripts/fitness.sh` checks it. The errors of the
  other crates are types, with their English.
- **Two catalogues, by who draws.** `ui/src/texts/` has what the pages say, and
  `crates/plinth-tauri/src/say/` the tray, the titles and the native dialogs, one file for each language.
  They are types, not files read at run time: a text that is missing does not compile. The built-in
  templates bring their own texts by language, as any other.
- **The window is told in its address,** `index.html?lang=es#settings`, so it never paints in English
  first. When the user picks another language, `language-changed` carries it to every window.
- **What is chosen is a preference,** kept by the panel with the others; nothing chosen follows the
  languages of Windows, in their order, as they were when Plinth opened. `Mutex<Language>` is a copy,
  locked last, after the panel.

## Widgets

A widget is a **brain** and its **looks**. The brain is a WebAssembly module that answers what to show;
a look is an SVG with its styles that draws it. Plinth trusts neither, though today it ships them all.

| What | Where |
|---|---|
| What a template asks for: `WidgetUse`, its name, its look and its `params` | `plinth-domain`, `widget.rs` |
| What a brain is asked and answers, as types: `WidgetAsk`, `WidgetAnswer` | `plinth-domain`, `widget.rs` |
| The port `Widgets`, the card (`WidgetCard`), which value of a setting wins (`resolve`) and when a brain is asked (`ask_widgets`) | `plinth-application`, `widgets.rs` |
| The colours of its key and of its drawing | `plinth-application`, `query_render_state_with` |
| What a template changes of it: `WidgetLooks`, its settings and the parts of its looks | `plinth-domain`, `widget.rs` |
| The `widget.yaml` that says so, and its pictures | `plinth-infra`, `widget_yaml.rs` and `template_fs.rs` |
| What is wrong with it (`check_widgets`, `check_colours`) | `plinth-application`, `widgets.rs` |
| The files, the JSON, the interpreter and the check of the drawings | `plinth-infra`, `plugins/` |
| The card, the source of the brain (`brain.ts`), the compiled one (`brain.wasm`) and the looks | `plugins/<name>/` |
| What the user chose of it (`PluginPrefs`) and the port that keeps it, `PluginStore` | `plinth-application`, `ports.rs` |
| The file it is kept in, `plugins.json` | `plinth-infra`, `plugins/settings.rs` |
| Its page in Plinth settings, and who changes it and tells the panels (`KeptPlugins`) | `plinth-tauri`, `plugins.rs`, and `ui/src/components/plugins/` |
| The drawing on the panel, in a shadow root of its own | `ui/src/components/WidgetCell.tsx` |

**The cage** (`wasm.rs`). A module that asks for anything from outside is refused before any of it runs: a
brain can open no file, no connection and no program, since it is given no function. Each question is asked
in an instance of its own, which ends with the answer, so a brain remembers nothing. A question may take
`QUESTION_FUEL` units of work, its start with it, 4 MB of memory and 4096 elements of a table. Past any of
them it is cut, and so is one that breaks, even if what panics is the interpreter.

**What they say to each other**, version 1 (`abi`). The module exports `memory`, `alloc(length) -> place` and
`handle(place, length) -> place and length`, the place in the upper 32 bits. Both are JSON:

```json
{"abi":1,"do":"show","params":{"measure":"cpu","unit":"percent"},"settings":{"cpu_warn":70,"cpu_alarm":80},
 "readings":{"cpu":{"percent":46},"memory":{"percent":61,"tenths":195,"total_tenths":319}}}
{"value":{"kind":"percent","number":46},"level":"ok","numbers":{"fill":46,"points":4,"mark":0}}
```

Only what its card says it `reads` is told, and what could not be read is not there. `value` is `percent`,
0 to 100, or `gigabytes`, in tenths, or nothing, which is the dash. `level` is `ok`, `warn` or `alarm`.
`numbers` are 16 at the most, whole, from −100000 to 100000, and each has the name of a word. An answer
of more than 8 KB, or with any other field, is no answer. So **an answer has no way to ask for a key**:
nothing of a widget reaches `InputSender`, and `press` does not know there is one. Plinth writes the number,
its decimals, its unit and the dash.

**When** (`ask_widgets`). With the readings, every two seconds and only on screen; each reading is asked
once a round for every panel. A brain is not asked again what it has answered: only when a reading it
takes, its settings or its `params` change. A look at a panel asks for 30 ms (`ASK_FOR`) and one question more
at the most; who is left goes in the next look, and is told what the others were (`ForWidgets`): the CPU is
not measured again a moment after. One that fails leaves its button with its name and a dash,
is asked again two seconds later, and the others go on.

**The looks** (`look_svg.rs`). One is refused if it has a `script`, a `foreignObject`, an `iframe` or an
element that is not of SVG, an attribute that runs something, or anything that points out of the drawing.
They travel apart from the view, as the images do: `widget_looks` gives them by their key,
`performance-meter/radar`. On its host each finds `data-level`; each number, as `--n-<name>` and
`data-<name>`; each part of its own, as `--w-<part>`; and `data-motion`, `full`, `steps` or `still`, which is
how the pictures of the panel move. What turns does so in `--w-steps` steps each turn: fifteen each second,
as the pictures of a template are drawn, and ten with `steps`. With each step all of the panel is drawn again, so
everything that moves does it at once: `WidgetCell` takes the turn to a whole number of steps, and begins what
moves with a step of the clock of the page (`keepInStep`). It draws the figure and no text. Its `shape` says where it goes: `square`, beside the texts or over
them, or `wide`, under them. With `"beats": true` the edge of its key beats in the alarm, with the same steps.

**Its colours** (`drawing_colours`, in `widgets.rs`) come from the token its card says, with the `tone` and the
`style` of the button. One that falls short of 3:1 against its key, at rest or as it is touched, goes lighter
or darker, in its own hue and just enough (`nearest_told`, in `contrast.rs`). What a template writes is painted
as it is, and `look_failures` says what falls short of it.

**What a template changes of it** is in `widgets/<name>/` of its folder, read with the template and with the
guards of its images: no link, nothing outside the folder, and every limit looked at before anything is opened or
unfolded (`strict_yaml::from_str_within`, for what a YAML repeats). It is read without knowing the widget: a value
is what it is written as, a colour, a time, a picture or a setting, and `widget_yaml` leaves out only what is none of them.
Its pictures are images of the template, after its own, so they have their still copies and their slowed ones. What the
card does not take is not used when it is painted or asked, and the template loads whatever there is:
`Loaded::widget_notes` has what was not read, `check_widgets` and `check_colours` say the rest, and **Template
check** shows it all.

**What the user chooses of it** is in `plugins.json`, next to `prefs.json`: which are off, which stopped and why, and
only the settings that were changed, so a new value of a plugin reaches whoever did not touch it.

```json
{ "plugins": { "performance-meter": { "off": true, "settings": { "cpu_warn": 60 } } } }
```

What this Plinth does not know in it, as a plugin it does not have, goes back to the file as it was. One that is not valid
is put aside as `plugins.broken.json`; one that cannot be read is never written over, and its page says why
(`unread`) until it is, which the next change tries. Of each setting the first that says
it wins, the user, the template or the card (`resolve`), and of two that cross the one that moves is not the user's.

**Changing it** (`KeptPlugins`). One change at a time: the file is written first, with no panel taken, and then each panel
is given what there is (`Panel::set_plugin_prefs`) and told with `panel-readings`, one after another. It asks its widgets
again in the next look, with what was read last. If the file cannot be written nothing changes. While a button of the page is
held down only the panels change, and the file is written once, as it is let go, or as the window closes with it held
(`settings_closed`), or as Plinth ends, which waits for it three seconds at most (`leaving`): the panels never stay with
what is not in the file. The commands wait in line, in the order
they came, on threads that answer nobody else: the main one never waits for them. To read which templates use a plugin all
of them are read, as the page opens and not with each change.

**One that fails** three times in a row, in all the panels together (`Widgets::settle`), is turned off after that round
(`stop_failed`) and kept so, with `untold`: nobody has heard of it. `plugin-stopped` only says that there is something to
ask for. The page of the panel asks (`take_plugin_stops`) with it, once it is listening, and as the panel is back on this
computer, and who asks first is told (`take_untold`). So one that stops before the page is there is said too, and if Plinth
is closed before, the next time. The log has what the interpreter said.

**To change a brain**, edit `plugins/<name>/brain.ts`, run `npm ci` in `plugins/` once and then
`node build.mjs`. The module is versioned with its source: CI compiles it again and compares the bytes.

## Three action categories

- **Game actions** → a semantic action resolved to keys by the game's keybind provider; they emit
  keys to the game through the OS input layer.
- **Literal keys** → a key, a chord (`shift+1`) or a macro of up to 16 steps written in the
  template (`keys`), sent in order with 30 ms between two steps. A chord holds its modifiers
  40 ms before, during and after its key (120 ms in all), so a game that reads the keyboard once
  per frame sees them; the next step starts 30 ms after the chord ends. The rule is the same for
  a game's keybinds. They emit exactly those keys, without the catalog or a provider, and hold
  nothing but key codes.
- **App actions** → navigate, toggle the lock, switch the sidebar side, quit, open a launcher.
  They **never touch the game**; they live in the runtime and are safe by definition. Quitting
  and opening a launcher are only reported to the host.

## Security boundary (closed catalog)

Three checks, three places:
1. **Shape (schema)** → infra, in the loader. A versioned JSON Schema is the contract; clear
   errors.
2. **Catalog membership** → domain authority, enforced in the infra mapper: when converting a
   string into an `Action`, an unknown action is refused with the code
   `InvalidCode::UnknownAction`. Because `Action` is a closed enum, **an unknown action cannot
   be constructed** → it cannot reach `press`.
3. **Business invariants** → domain (references (what `Action::references` names), lock,
   key bindings: one to 16 strokes, each a valid chord).

A template never carries a path or a command. It may name a launcher (`app.launch:<name>`),
which the catalog turns into `AppAction::Launch` only for a valid `LauncherName`; what a name
opens is defined by the user in `launchers.json` or shipped by Plinth, and the user can hide it.
A name no launcher shows is not on the panel, so an imported template cannot open anything the
user did not set up. It may name a widget too, which is one of Plinth's, with settings that are only numbers,
yes or no, or one of a list ([Widgets](#widgets)).

## Design tokens and template themes

`design/tokens.json` (a strict profile of DTCG 2025.10, held to the official test suite; see
[The token file](theming.md#the-token-file)) is the single source of the design. Rust embeds it; there is no CSS generator. A template may
carry a flat `theme` map that overrides the themeable tokens; six tokens (the three colours `Quit` starts from, the
touch floor, the height of the sidebar's indicator strip and the font) are fixed. The resolved theme travels in `RenderState` as CSS custom
properties, and the UI sets them on `.panel`, where `panel.css` reads them.

Free CSS cannot reach the UI, by three barriers: the schema checks the shape of keys and values,
Rust checks each entry against the catalog (exists, themeable, parses as its kind, in range) and
rewrites the CSS from numbers, and the UI's `themeStyle()` drops any name or value outside a
narrow pattern (no parentheses, so no `url(`). How to write a theme, and every token with its
range: [`theming.md`](theming.md).

## Game-agnosticism

Guaranteed by the `GameKeybindProvider` port (not by good intentions): `GameAction`s are
**opaque IDs** the domain does not interpret; only the SC adapter knows what they mean. Adding a
second game = a new implementation of the port, without touching the core.

## Testability

- **Domain**: pure unit tests, no ports.
- **Application**: use cases with **fakes** (`FakeInputSender` records the batches of keys
  sent, `FakeKeybindProvider` a canned table, `FakeClock` deterministic timing, `Timeline` one log
  of batches, waits and restores of the pointer in the order they happen, `FakeKeyboard` the keyboard
  several panels share, with the keys that are down, `FakeCursorKeeper` a
  count of restores, `InMemoryTemplateSource`) → the whole dispatch
  logic, from the compiled `Plan` to what it sends, is tested **without uinput, without SC,
  without root** (CI-safe). `Timeline` also records what every button of the built-in and the
  reference templates sends (`crates/plinth-tauri/tests/key-timeline.json`), and, after each
  template's entries, the tap of each button that changes in a language the template declares,
  on a panel in that language (`"language"`).
- **Infra**: the real uinput adapter is covered by an `#[ignore]` integration test (needs
  `/dev/uinput`), run on the developer's machine, not in CI.
- **UI** (`ui/`), three layers, none of them using the network:
  - **Vitest in jsdom** (`pnpm --dir ui test`, project `unit`): the logic without layout, such
    as the store, the swipe maths, the drag guard and the gesture classifier
    (`ui/src/gesture.ts`, a pure function over a button's pointers and a clock, which tells a tap
    from a long press and a double tap: the long press fires at `longPressMs` with the pointer
    still on the button, unless it left or a drag took it; on a button with a double tap a tap
    waits `doubleTapMs` for a second one, and only there; on a button that repeats, the pointer
    going down starts the repeat and its lift, leaving the button or a cancel ends it, once;
    tested with fake timers), plus the existing
    component tests.
  - **Storybook stories as tests** (same command, project `storybook`): every component in
    `ui/src/components/` has a `*.stories.tsx`, enforced by a unit test. Each story renders in
    headless Chromium, runs its `play` interaction and must pass axe. The Tauri API is mocked in
    `ui/.storybook/preview.ts`, and telemetry is off in `ui/.storybook/main.ts`. Browse the
    stories with `pnpm --dir ui storybook`.
  - **Playwright e2e** (`pnpm --dir ui e2e`): the built app in Chromium at the window's size
    with a fake backend, for layout, real mouse swipes and text selection. The fake backend
    copies by hand the template of the contract,
    `crates/plinth-tauri/tests/fixtures/view-contract.yaml` (a test template, not a bundled
    one), and is checked against Rust:
    `crates/plinth-tauri/tests/view_contract.rs` records the answers of the commands on that
    template in `ui/src/testing/fixtures/view-contract.json` (rewritten only with
    `PLINTH_UPDATE_FIXTURES=1`), and a unit test replays them against the fake. The folders are
    recorded on a variant of that template, `folders` (derived in `view_contract.rs`, so the
    sequences on the plain one never change), and the fake copies it as `FOLDERS_TEMPLATE`: it
    keeps the stack of open folders, applies each folder's `after_press` after a key, and learns
    which folder a button opens from its `opens` map, since the view only says `open_folder`.
- **The real panel** (`pnpm --dir ui e2e:real`, `ui/e2e/real/`): a build with `test-mode`, opened on
  Windows with a data folder of its own and driven through the debugging port of its WebView2,
  which the tests open and Plinth never does. A real click and an injected finger
  (`windows.ps1`) press its keys, and a Notepad in front receives them. The job `real-panel` of
  the `Windows` workflow runs them on every push, in parts at once
  (`ui/playwright.real.config.mjs`); anywhere else they refuse to start without
  `PLINTH_TAKES_OVER_THIS_PC=1`. `lock.last.mjs` locks the session for real, which nothing there can
  undo, so it runs once all the others of its part have passed.
- **What a template costs** (`pnpm --dir ui measure`, `ui/scripts/measure.mjs`): the one thing GitHub
  cannot say, since it has no graphics card. It opens a test build with a record on the user's
  display, next to their own Plinth, and `measure.ps1` looks at it from outside: the processor
  time of Plinth and of the WebView2 processes of its folder, the graphics card from Windows'
  counters, and two pictures of the window. With `--hidden` it minimizes the panel first and takes none.
  `measure-radars.mjs` runs it in turns with Night Shift as it is and as it was, with texts in the place of its
  radars (`crates/plinth-tauri/tests/fixtures/night-shift-text/`), and says what the radars cost. GitHub runs it too, to
  know that it works.

Commands: see [Development](development.md) and [Input on Linux](input-linux.md).

## Quick map

- Dispatch (the heart): `crates/plinth-application/src/usecases.rs`.
- Security boundary: `crates/plinth-domain/src/catalog.rs` and `action.rs`.
- SC adapter: `crates/plinth-infra/src/keybinds_sc.rs`.
- Template contract: `schema/plinth.template.schema.json` + `template_fs.rs`.
- The cage of the widgets: `crates/plinth-infra/src/plugins/wasm.rs`.
