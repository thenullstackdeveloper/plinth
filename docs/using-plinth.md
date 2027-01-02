# Using Plinth

Plinth puts a strip of big buttons on a small screen. Tap one and its keys go to the game, which
never loses the keyboard. This page explains the panel, its settings and how to set up a touch
screen.

Every menu and setting is called here by its name in English. If your Plinth speaks another language, pick
**English** in [**Language**](#language) while you read.

- [The panel](#the-panel)
- [The tray icon](#the-tray-icon)
- [Plinth settings](#plinth-settings)
- [Using a touch screen](#using-a-touch-screen)
- [What Plinth never does](#what-plinth-never-does)
- [When something is not right](#when-something-is-not-right)

To choose what the buttons do, see [Your templates](your-templates.md).

## The panel

![Plinth's panel with its desktop template: the time, the CPU load, the memory in use, the volume keys and a key for each of five folders, and on the right the sidebar with Back, Lock, Mouse and Quit](images/desktop.png)

The first time, the panel opens as a 900×300 window near the top-left corner of your main display.
Choose where it goes in [Plinth settings](#plinth-settings).

**Run the game in a borderless mode.** In World of Warcraft it is *System → Graphics → Display
Mode → Windowed (Fullscreen)*. It is how Plinth is tested.

### Buttons

- A tap sends the button's keys to the window that has the keyboard, which is the game. They go once,
  when you lift the finger or the mouse button.
- Lifting outside the button sends nothing, and neither does a swipe.
- A template can give a button more than a tap: something else on a long press or a double tap, a key
  that stays down until you touch it again, or keys that repeat. Without that, holding a button does
  the same as a tap. Nothing fires on its own: it all starts with your gesture and stops when you stop
  it. See [The template format](templates.md#pages-and-buttons).
- The shortcuts of the built-in **Night Shift** template are those of Windows in English. An app with
  translated shortcuts, such as Notepad in Spanish, may use others.

### Pages and folders

- Swipe left or right to change page, with a finger or by dragging with the mouse. A swipe can
  start anywhere on the page, even on a button, without pressing it.
- At the first and the last page the panel springs back. Inside a folder, swiping back from its first
  page closes it.
- A button can open a folder, with pages of its own. `Back` in the sidebar leaves it, and some
  folders close by themselves after a key.

### The sidebar

It stays on screen whatever the page. Each template chooses its buttons; Plinth's own have these:

- **Lock** stops what would change the page or close the panel: swipes, folders, `Back`, `Home`,
  launchers and `Quit`. The other keys keep working. While it is on, the button is lit.
  A template can change this button by button: lock a key, or leave a page button working.
- **Mouse** keeps the mouse off the panel or lets it in. It looks pressed while the mouse is kept
  off. It is the same choice as [Keep the mouse off the panel](#keep-the-mouse-off-the-panel):
  each shows what the other did.
- **Quit** asks first, then closes Plinth. For an instant the question takes no answer, so that a double tap
  neither closes Plinth nor takes the question away. While the panel is locked it does nothing, unless the
  template allows it.

A template with several pages or with folders also has **a strip at the top** that shows where you
are. It draws one dot per page, with the current one highlighted, or a counter like `3/12` when
there are too many. Inside a folder it shows the way to it. Touching the strip does nothing.

### On a phone or a tablet

A template is the same on every screen, and a small one may not have room for all of it. Then Plinth draws it
smaller, all of it at once, and only as much as it takes: down to 75 % of its size and no further.

- A button of a page never measures less than 48, nor one of the sidebar less than 44, in the points the device
  measures its screen in. That is what a finger needs. Those of the sidebar do not get smaller than that when the
  rest does.
- A template that does not fit even so cannot be chosen for that device, and Plinth says why. Many that do not fit
  upright do with the device on its side.
- Upright, the sidebar is a row under the page, or over it, and the page has the whole width. A button that moves
  the sidebar (`app.switch_sidebar`) takes it up and down there. On its side it goes on the left or on the right,
  as on the PC, and each way of holding it keeps its own choice.
- Turning it keeps the page you were on, and the lock.

The panel of the PC is never made smaller.

## The tray icon

Plinth has an icon in the Windows notification area. Its menu has:

- **Templates**, with the ones that come with Plinth under **Built-in** and yours under **My
  templates**. Pick one to put it on the panel, and Plinth opens with it next time. The one on
  the panel has a check mark. While the panel is locked they are greyed: unlock it first.
- **Import Stream Deck profile…**, inside **Templates**: see
  [Importing a Stream Deck profile](your-templates.md#importing-a-stream-deck-profile).
- **Reload templates**, also there, reads both folders again, so a template you have just added or
  fixed is listed without restarting Plinth, and your launchers too. If the panel is locked and that takes away
  the way to its button to unlock it, it is unlocked.
- **Open templates folder**, also there, opens your folder in the Explorer, and creates it if it
  does not exist yet.
- **Settings…** opens Plinth settings.
- **Quit** closes Plinth, even while the panel is locked.

With the game in *Windowed (Fullscreen)* the taskbar is hidden, so using the tray means leaving the
game for a moment. The panel itself never takes the focus.

## Plinth settings

![Plinth settings: at the top the template, on the left the menu with Panel, Templates, Buttons and Applications, then a map of the displays with the touch screen chosen and the panel drawn small, and on the right the rest of the settings](images/settings.png)

An ordinary window for the mouse, made for your main display: the template at the top and, on the left,
a menu with **Panel**, where the panel goes and how it looks, **[Templates](#templates)**, all there are,
**[Buttons](#buttons-1)**, what each one does, **[Applications](#applications)** and **[Plugins](#plugins)**. Open it with **Settings…** in the tray. Every change applies
at once and is kept for next time, except those of the buttons, which wait for **Save**. If one is refused, the reason is read
at the foot of the window.

It grows by itself when what is in it needs more room, up to that of your display. Make it larger and, in
**Buttons**, your template is drawn larger too, to press and drag on it. Give it another size and it keeps
yours until you close it: what does not fit is reached by scrolling.

### Template

The one on the panel, and the way to change it. It lists the same templates as the tray, with the
same marks, and a template you have just added is there when you come back to the window.

- One that does not load or does not fit is refused, and the panel keeps its own.
- A line says so when the one you chose is not on the panel, because an application has its own
  there, its display is missing or it no longer loads or fits. It also says when the panel is waiting
  for an answer, or is locked and its template cannot change.

### Where the panel goes

A map of your displays as Windows arranges them, each with its name and its resolution, and the main
one marked. A display Windows has no name for reads `DISPLAY2`. **Click one to put the panel there.**

Under the map, a line says where the panel is now, and your panel is drawn small, as it looks there
with the settings chosen. It is only to look at.

If the display you chose is not connected, the panel is a window on the main display. It is also when
neither your template nor **Night Shift**, which Plinth tries next, fits it. A line under the map says so
and your choice is kept.

**The size of the panel** is 900×300 as a window. In full screen it is the size of the display in
scaled pixels: 2560×1440 at 150 % is 1706×960. A display on which the template on the panel does not
fit is refused, with the reason, and the panel stays where it was.

The tray and this window check every template against that size with keys of 64 pixels, whatever your
[Key size](#key-size). So only one that needs a larger panel even then is listed as `name (invalid)`.

### Show the panel on this PC

On by default. Turn it off and the panel goes away: what its buttons held or repeated stops, the lock goes
off, and Plinth goes on in the tray and in this window, also after you restart it.

- Turn it on and it is back where it was, on its display and with its template. If an application with a
  template of its own is in use, it has that one.
- While it is off, the mouse and the windows can go where it was, whatever the two settings that keep them off
  say. Your choices are kept for when it is back.
- What fails while it is off, or fails as Plinth starts with it off, is told in this window. If it was as Plinth
  started, the window does not open for it: it is there when you open it.
- Everything else can still be changed, also if the panel was locked: it is back unlocked. A
  template you pick, make or save is ready for when it is back, without asking, even with an application in use
  that has its own. [Templates](#templates) says **Ready for the panel** of it, instead of **On the panel**.

### Show as

- **Full screen** fills the display you chose. It is the way to use a touch screen.
- **Window** is the 900×300 window on it, which is how Plinth starts the first time, on the main
  display. If you make another display the main one, that window goes with it.

### Sidebar side

**Left** or **Right**, for either hand. The first time Plinth starts, the template's `default_side`
decides. After that the side saved last does, even with another template.

Plinth's own templates leave the side to this setting. One of yours can also have a button that
moves the sidebar (`app.switch_sidebar`), and it changes this same choice.

### Keep the mouse off the panel

On by default. While the panel is full screen on a display that is not the main one, the mouse stops
at its edge and slides along it instead of going in. A finger still presses the buttons.

As a window, or full screen on the main display, the mouse goes in as usual. Turn it off to let the
mouse in everywhere, or touch **Mouse** in the sidebar of Plinth's templates.

### Keep windows off the panel

On by default. While the panel is full screen on a display that is not the main one, the window of another
application that opens or falls there goes to the main display within a second. Under the panel you could
neither see it nor drag it.

- It keeps its size and is seen whole; one that does not fit is made smaller. An application that remembers
  its place opens on the main display from then on.
- **It takes no focus.** You stay in your game, and a window that was behind it arrives behind it.
- The windows that were already there leave too: as you turn it on, as Plinth starts and as you put the panel
  on that display.
- Dialogs leave too, such as "Save as" or the properties of a file, even when their application is on
  another display.
- A maximized window arrives maximized, and stays on the main display when you restore it. A minimized one stays
  minimized, and leaves when you open it. One snapped to a side arrives with its normal size, not snapped.
- While you drag a window it is not moved. Drop it with most of it on the panel and it leaves; otherwise it stays
  where you dropped it.
- These stay where they are: the windows of Plinth, the taskbar and the Start menu, palettes of tools, one always
  on top, and a game or a video that fills the display. While Windows says that a game has the display for itself, no
  window is moved.
- When the displays come back on, or one is connected, Plinth waits about four seconds for each window to go
  back to its place, and only then moves those left on the panel. With the displays off or the session locked it moves
  none.
- Some windows do not let themselves be moved: the Task Manager and those of programs opened as administrator,
  unless Plinth is one too. Plinth tries three times and leaves them. To take one out yourself, choose it with
  `Alt+Tab` and press `Win+Shift` and an arrow, which sends it to the display on that side.
- One that leaves and comes back on its own is moved three times in a minute, and then left there for a minute. It is
  the same if you are the one who sends it with the keyboard: the fourth time in a minute it stays for a minute. One
  you drag there always leaves.

As a window, or full screen on the main display, the panel moves no window.

### Layout

- **Fill screen**, the default, stretches the buttons until they cover the whole panel. Their icon
  and text grow with them.
- **Fixed keys** draws every button as a square key of one size, centred, with the empty keys
  showing.

Changing it is never refused.

### Key size

**Small** (64 pixels, the default), **Medium** (80) or **Large** (96). Bigger keys are easier to hit
with a finger; smaller ones let more of them fit.

- **It only counts with Fixed keys**, where it is the side of every key. **Fill screen** sizes the
  keys itself, down to 64 pixels, so there none of the three can be picked and your choice is kept.
- **If your size does not fit** the template on the panel, its keys take the largest smaller one that
  does, the same on every page and in every folder. Yours comes back where it fits: with another
  template or on another display.
- **The sizes that do not fit cannot be picked.** The one marked is the one your keys have, and a
  line says which are too big. Pick the marked one to keep it for good.
- **A template whose theme asks for bigger keys keeps them.**

Another line says how many keys fit, such as «Up to 3 rows × 8 keys». It counts keys
of 64 pixels with **Fill screen**, and of the size they have now with **Fixed keys**. Use it as a
guide to how big a page can be: it is counted with the default theme, and a template whose theme has
other key, gap or sidebar sizes may fit a different number.

### Animations

A list with three ways to move:

- **Always animate**, the default, slides the pages and zooms into a folder and out of it, even when
  Windows asks for less motion. A key shrinks a little while it is held, if the template asks for it. A
  template can also ask its pages to fade or to change at once.
- **Follow Windows** does so only while Windows' **Animation effects** are on (*Settings →
  Accessibility → Visual effects*), and fades while they are off.
- **Reduce motion** fades instead, and a held key keeps its size.

### Moving pictures

How much the backgrounds and the keys of any template move. It changes at once, and Plinth remembers it:

- **Quality**, the default, moves them as they are drawn.
- **Balanced** shows about 10 pictures a second of each, as sharp as before and in the same time, so they
  cost less to draw. A radar goes round in ten steps each second, and not in fifteen.
- **Performance** leaves them still, on their first picture.

Some move with **Balanced** as they are drawn: an animated SVG, and many GIF and WebP files, whose
pictures need the ones before them. With **Reduce motion** they all stand still, whatever you choose here.
The small panel in **Buttons** does the same, with a picture of yours that is not saved yet too.

### Language

Plinth speaks English, Spanish, Brazilian Portuguese, French, German, Polish, Russian, Simplified Chinese,
Japanese and Korean, and so do the templates it brings.

- **System default**, the one it starts with, is the first of the languages of Windows that Plinth speaks,
  in any of its variants, or English. It says which one that is.
- Any other changes everything at once: the panel, the windows and the tray. A template is shown in
  it if it has it. The keys do not change: they follow Windows.

To follow these guides pick **English**: they call every menu and every setting by its name in it. The
setting has the word **Language** beside its own name in any of the ten, so you can find it again.

A wrong word, or a better one? [Tell us](translating.md#propose-a-correction).

### Template check

The pairs of colours of the template on the panel that are too close to read well, such as `dim ·
color.button.text.rest on color.button.background.rest · 1.1:1 (needs 4.5:1)`, or **No contrast
problems**. It only warns: the template stays as it is.

Under them, the languages the template is in, and how many texts each one lacks, such as `French: 3 texts
missing`: those are shown in English. How to write them is in [Languages](templates.md#languages).

With them is what is wrong in what the template changes of a widget, such as `performance-meter: radar has no
“sinal”`, and which widget it asks for that Plinth does not have. The template works all the same, and that part is as
the widget comes: see [What a template changes of a widget](templates.md#what-a-template-changes-of-a-widget). Of a long
list the first 50 are there, and how many more, such as `and 37 more`.

Plinth settings and the import window always use Plinth's own colours, whatever the template's theme.

### Templates

Every template there is, yours under **My templates** and those of Plinth under **Built-in**. Each one says
what game it is for, which applications use it and whether it is on the panel; one that does not load or
does not fit says why. What is done here is done at once.

- **New template** makes one of yours, puts it on the panel and opens it in [its buttons](#buttons-1). It asks for a
  title, of up to 40 characters, the game or program if you want, and what to start from. **Blank** has a page
  with the time and a sidebar with **Back**, **Lock**, **Mouse** and **Quit**, in the language of Plinth. From
  another, it has everything the other has, with its images, and its game unless you write one. One that does not load or does not
  fit the panel is not in the list.
  - If the title is taken, the new one has it with a number, and Plinth says so.
  - With changes in the buttons that are not saved it asks first, and **Stay here** makes nothing.
  - While the panel is locked it is made all the same, and Plinth says to unlock the panel to put it there. While
    an application has its own template on the panel, it is made and the panel asks whether to change. In both
    your changes stay.
- **Put on the panel** changes the one on the panel, as choosing it at the top does. With changes in the
  buttons that are not saved it asks first, and while the panel is locked it cannot be pressed.
- **Edit**, on the one that is on the panel, goes to [its buttons](#buttons-1).
- **Rename**, the pencil on each one of yours, changes its title, of up to 40 characters, and its game. `Enter`
  or **Done** keeps them, and `Esc` leaves them as they were. The new title is seen at once in the tray, in the settings and
  on the panel; the template stays on the panel and with its applications, and changes in its buttons that are
  not saved stay too. Its folder keeps its name. Two of yours cannot have the same title. Those of Plinth
  keep theirs.
- **Duplicate** makes a copy of one, with its images, among yours, and leaves it ready to be given a title.
  Meanwhile it has the one of the other with a number: `Night Shift 2`. One that does not load or does not fit
  the panel cannot be copied here. The panel keeps the one it has, and the applications theirs. A template with changes that are not saved is copied as it is saved, and a
  line says so.
- **Delete**, the bin on each one of yours, asks first. The question says whether it is on the panel and what comes
  in its place, which applications use it, and whether changes that are not saved would be lost. It goes to the
  Recycle Bin of Windows with its images. **To take it back,** restore it there: it is in the list again when you
  come back to the window. The applications that used it do not get it back.
  - If it was on the panel, the panel changes to the one of the application in use, for one you put there by hand,
    or to the one you had chosen; if it was that one, to **Night Shift**. With the panel
    [off](#show-the-panel-on-this-pc) it is always one of these two, and that of the application comes when it is back. If an application has its own on the panel,
    the panel stays as it is, and **Night Shift** comes when you leave the application.
  - The applications that used it are left without a template and leave [Applications](#applications). If their list
    cannot be written, Plinth says which ones are still in it.
  - If Windows cannot take it to the Recycle Bin, as with the bin turned off or on a network drive, nothing is
    deleted: Plinth asks whether to delete it permanently. If it is too big for the bin, Windows asks before Plinth.
  - While the panel is locked, the one on it cannot be deleted. If it cannot be deleted, because another program has
    one of its files open, it stays where it was and Plinth says why: here or, if you closed the settings meanwhile,
    on the panel.
  - Those of Plinth cannot be deleted.
- A template written with YAML shortcuts, the signs `&` and `*`, can only be changed by hand, in its file: it is
  neither renamed nor copied here, and Plinth says so.
- **Import Stream Deck profile…**, **Reload templates** and **Open templates folder** do the same as in
  [the tray](#the-tray-icon).

### Buttons

What each button of the template on the panel does, to see it and to change it. Nothing here presses a key
or moves the panel.

- At the left, a tab for each page, those of a folder with their path (`Raid › Marks`), then the page in
  small and its buttons in a list, with what each one does. A dot marks a button that does something else
  with a long press or a double tap. The search looks for a name or a key in every page.
- At the right, the button you choose. **To change its key,** press on the key and then the new one, alone or
  with `Ctrl`, `Shift`, `Alt` or `Win`. While it waits, `Esc`, `Tab`, `F5` and the shortcuts of the window are
  keys like any other. A press anywhere else leaves the key there was.
- **Choose from the list of keys**, beside the key, has every key Plinth can send, by groups and with a search:
  `F13` to `F24`, those of the media and the ones Windows keeps for itself. There you also add or take away
  `Ctrl`, `Shift`, `Alt` and `Win`.
- On Windows the keys are read as your keyboard has them (`Ñ`, `º`, `Ç`). Another keyboard layout changes how
  they are read, not which key is pressed. `AltGr` can be a key by itself; with another one Plinth does not
  combine it, and offers `Ctrl` and `Alt` with that key, which Windows takes for the same: if `AltGr` and `N`
  type an `ñ` on your keyboard, so do `Ctrl`, `Alt` and `N`.
- Each button has three gestures, **Tap**, **Long press** and **Double tap**, each with what it does: a key,
  opening an application, going to a page or a folder, or something of Plinth, such as locking the panel. With
  a double tap, the tap of that button waits a moment to see whether the second one comes.
- A key is pressed **Once**, **While you touch**, **Until another tap** or **On a loop**; the second and the last
  ask every how many milliseconds. What does not go together is dimmed, with the reason under it: a button holds
  or repeats one key at a time, and `While you touch` leaves no room for the other gestures.
- A **Macro** is a list of steps: keys, keys held for a time, waits, and going to a page or a folder. Each one
  shows what it has, and is moved with its arrows or by dragging it, duplicated or removed. **Record keys** adds
  each key you press, in a row and with no waits, until you press it again. Under the list you see how much of the
  most it takes: 16 steps and 3 seconds. One that is too long, or that ends in a wait, says so and cannot be
  saved. It goes once or on a loop, and on a loop it only presses keys.
- **Look**, beside the gestures, has the **Icon** of the button. **Choose…** opens the more than 6,000 icons Plinth
  brings, with a search. Their names are in English: `sword` for a sword. The one you pick is at once in the small
  page, and on the panel once you save. The button beside it takes the icon away. Point at the small icon to read
  what it is called. **Choose a file…**, in that list, puts a picture of yours in its place.
- The **Image**, in the same row, fills the button with a picture of yours: PNG, JPG, WebP, GIF or SVG, still or animated. It is copied
  to the template when you save, and yours is only read.
- A still picture that is too large is made smaller until it fits, and it says so. The most is 1024 × 1024 pixels and
  1 MB, or 256 × 256 and 256 KB for an icon. One that only weighs too much keeps its size, and it says how much it
  weighed and weighs. An animated one or an SVG over that is not put.
- Nor is a photo of more than 32 MB or 50 megapixels, or a file in another format, such as the HEIC of some phones: it
  says why. A template takes 64 pictures and 16 MB of them.
- Without **Show it on the button** the name is not seen on the key; it is still its name in the list and for a
  screen reader. If there is no icon or image either, it says that the key will be blank.
- There too, the **Tone**, one of twelve or the template's, and the eight **Colours**: the background, that of the
  button while it is touched, the text, the icon, the border, the halo, the shadow and the disc behind the icon.
  Press one to change it with the picker of the system or by its code, `#rrggbb`, and all but the text and the icon
  with its opacity. A dot marks those you changed. They go back to the tone's one by one or all at once. The small
  page has the colours of the template, and shows the one of the touch while you choose it.
- If the name, the second text, the icon or the border is hard to see in those colours, it says so under them, in
  one sentence, with the contrast there is and the one each needs. It warns, and lets you save. Over an image it cannot be measured, and it
  says that. With a background behind a button of a page, what reads badly comes with a word that the background is
  not measured. A button of the sidebar is measured on the colour of the sidebar; if the template has a picture behind
  the whole panel, it says that it cannot be measured on it.
- A button of the sidebar and the one that quits Plinth are changed as any other. The one that quits starts red. It
  always asks before it closes Plinth, whatever it looks like, and the button that closes it there is always red.
- **Size**, in **Look** too, is how many cells of its page a button takes, with `−` and `+`. You can also pull the
  corner of the button chosen in the small page, or press `Ctrl`, `Shift` and an arrow on it. It does not grow over
  another button, which it names, nor out of the page. The buttons of the sidebar are all of one size.
- **Duplicate**, the first sign beside the name, puts a copy of the button in the first gap of the page where it
  fits, or of one cell if there is only room for that, and chooses it. The copy has all the first one has and is on
  its own: change either, or take the first one away. With no gap, it says so.
- The applications are those of [your list](templates.md#launchers). A button that opens one this
  computer does not have is dimmed in the list, with the reason, and is not on the panel.
- **A button of two states,** or one that changes past a limit, has its **states** over the tabs: `Off` and `On`, or
  `Normal` and each limit. With more than three they are in a list. Choose one, and the small page shows the button so.
  In a state you change its name, its keys or its macro, and its icon, image, tone and colours. One that the file has
  twice is there twice, the second one with a `(2)`: the panel only shows the first.
- **What a state does not have of its own is the button's.** One of them is the button itself: what you change in it
  changes the others too, but for what they have of their own, and it says so beside them. With limits it is `Normal`.
  With two states it is the one the file does not write: `Off` if it only has `on`, and `On` if it only has `off`. If
  it has both, there is a third one for that, `In both`.
- The button that locks the panel and the one that keeps the mouse off have both too, `Off` and `On`, though the
  file writes neither. Until you put something on `On`, it has the look the template gives to what is on; from then
  on the rest is as in `Off`, and it says so. It goes back when you take the last thing away. It is seen `On`
  however it is turned on, with the button or in Plinth settings.
- In their `On` you change the name, the icon, the image, the tone and the colours, but not the keys: on or off, those
  buttons do the same. With an image, it warns if `On` would look like `Off`, and lets you save. If you give such a
  button something else to do, its look when on goes, and it says so; it can be undone.
- To go back to what the button has, there is a **Back to the button’s** beside the icon and the image, under the keys
  and with the colours, and an arrow beside the name. A name that you delete goes back too. In the file, a state can
  also have an empty name, `label: ""`: then no name is read on the button, and it says so where the name goes.
- The long press, the double tap, the size and whether the name is seen are the same in every state, and a state only
  sends keys. Which states there are, and their limits, are changed by hand, in the file.
- An action this window does not know stays as it is, and is changed by hand too.
- **Add a button** puts a new one in the first gap, and so does pressing a gap, which has a `+`; the sidebar has
  one while another button fits. It has only a text: give it a **Name** and something to do, and until then it is
  not saved. **Remove the button**, the other sign beside the name, takes one away, unless it is the last of its
  page or the only way into a folder or out of it, and then it says so. If it is the only way in, it offers to
  delete the folder with it.
- **Add a widget**, beside it, puts a Performance Meter in the first gap of the page: a button that draws the load
  of the processor or the memory in use. With no gap, it says so. It needs nothing to do: its gestures start with
  **Nothing**, and each can have what any other button does.
- A button with a widget has one tab more, **Widget**, and it is the first one: what it measures, its **Drawing**
  (`Radar`, `Gauge` or `Bar`), and whether its **Number** is seen. The memory is said in percent or in gigabytes.
  While the button is called as Plinth called it, `CPU` or `RAM`, its name changes with what it measures; one of
  yours stays. Under **Look** there is no icon, and the image goes behind the drawing.
- Under that, `Radar in this template` (or `Gauge`, or `Bar`) has the colours, the images and the time of the drawing that
  the template can change: those of the drawing and those of the key. They are for every key of the template
  with that drawing, on any page and in any folder, and it says how many there are. They are seen at once in the small
  page, and on the panel once you save.
  - A colour is shown as it is painted. One you do not choose goes lighter or darker by itself if it is not told from its
    key; one you choose is used as it is, and it says there if it has too little contrast. Over an image Plinth cannot measure it.
  - `Glass` is an image under the drawing. `Glass in the warning`, in the gauge and the bar, and `Glass in the alarm`
    are the ones of those levels; without one, the key has only its colour there. They are like any other image
    of a button, and go in the folder of the template when you save.
  - The arrow beside a part takes it back to the default, and **Back to the default**, at the end, all of those of the
    drawing. Each one is undone at once.
  - All of it is saved in a file of its own, `widget.yaml`, together with the template: both or neither. The limits it
    may have stay as they are: here you change yours, in [Plugins](#plugins). If that file cannot be read, or changed without losing
    something, it says why there, and is changed by hand: see
    [What a template changes of a widget](templates.md#what-a-template-changes-of-a-widget).
- The small page shows each widget with its drawing and its colours, those of the template too, always at 46 % for the
  processor and 61 % for the memory: nothing is read there. Your limits of [Plugins](#plugins) count there too. If you
  turned Performance Meter off there, or it stopped, its tab says so, and you can change it all the same. The list says
  what each one measures.
- **Turn it into a widget** is in every button of a page that shows the processor or the memory as a text. It keeps its place,
  its size, its name without the number, its colours, its image and what each gesture does, in every language. A widget has no second text,
  no icon and no states for a limit: what the button has of those goes, and so does what it said or the keys it
  sent past a limit. One with an `every_ms` is read every two seconds from then on. It says all of it before you press it, and one undo brings it all back. In the file, a comment beside what goes, goes too.
- The **Name** changes in the language you see it in, and the others stay. If the button has none in yours, you
  see and change the English one, and it says so. Keys that change with the language of Windows change only in
  yours; another kind of action changes them in every language, and it says so first.
- Under the small page, **Rows** and **Columns**, up to those that fit your panel with small keys. The last one
  goes only if it is empty. If the page no longer fits the window of 900×300 it says so, and it can be saved.
- **Pages**, beside the tabs, shows every page and folder in place of the button, each folder under the page that
  opens it; those the sidebar opens go apart. Choose one to see it in small, also with the arrows and `Enter`. A
  button you press, or the `✕`, brings the button back.
  - **Add a page** puts one after the others, without buttons and of the size of the one you see. It is not saved
    until it has a button, and the foot says which page it is. **Add a page inside**, with a folder chosen, puts it
    in the folder, with a `Back` button.
  - **Name of the page** takes up to 24 characters, and changes in the language you see it in. Without one, the page
    is called by its number, in every language. The buttons that lead to it say the new name.
  - The arrows beside a page put it before or after the next one of its place. The first one is the one that opens.
  - **Add a folder** puts one in the page you see, also inside another folder: a button that opens it in the first
    gap, and a page in it, of the size of the one you see, with a `Back` button. Without a gap it is not added, and
    it says so. It is not saved until you give it a **Name of the folder**, of up to 24 characters. The button that
    opens it is renamed with it while both are called the same.
  - **After one of its buttons is touched** says what the folder does: it closes, which is what a new one does, goes
    back to the start, or stays open.
  - **Delete the page** and **Delete the folder** say first all that goes: the pages with their buttons, the folders
    there is no other way to, and what leads there from other pages. A button whose tap leads there goes whole; of a
    long press or a double tap, only that; and a macro loses that step, with the waits left at its end. What a button
    does in other languages counts too: if one of them is left with nothing, all of that gesture goes. One undo
    brings it all back.
  - The only page of the template or of a folder is not deleted, nor is a page or a folder that would leave another
    page empty or another folder with no way out, and it says why.
  - **The whole template**, before the first page, has its **Theme**: one of the six of Plinth, each with a sample.
    The small page has its colours at once, and **Look** says of each button what reads badly with it; how round the
    buttons are and how thick their border is are seen on the panel, once you save.
  - If the template has colours and sizes of its own over the theme, it says how many. They stay with any theme;
    **Remove them** takes them all away, and undoing brings them back. In the file, a comment in a line of its own
    stays, and one beside a value goes with it. If a page no longer fits without them, the foot says so.
  - There too, its **Background**: a picture of yours, still or animated, of the same formats as on a button. It goes
    **Behind the whole panel**, the sidebar too, or **Only behind the pages**, and you can take it from one to the
    other. A template whose file has the two shows both, and each is changed or removed on its own.
  - A large picture takes a moment. It takes the place of the one you pressed **Change…** on, wherever you moved it
    meanwhile. If you went on to another page, button or template, or removed it, it is put nowhere, and the foot
    says so.
  - A page can have a background of its own: choose the page, and there it is. Without one it has that of the
    template, and **Remove** goes back to it.
  - The small page shows them at once. The most for a background is 2048 × 2048 pixels and 4 MB: a still one over that is
    made smaller or lighter, and it says so, and an animated one or an SVG is not put. They count among the 64 pictures and
    16 MB of the template. It is copied when you save, and yours is only read.
- **To move a button,** drag it to a gap, or over another one to change places. Hold it over the tab of another
  page to go there. The ones of the sidebar stay in it. With the keyboard, `Ctrl` and an arrow. One that does not
  fit, or that would leave a page empty or a folder with no way in or out, goes back and says why.
- **Copy** and **Paste** take what a gesture does to another one, of the same button, of another or of another
  template. Each copy is on its own. What cannot go there says why: a page this template does not have, for
  instance, or one that is called in another way than where you copied it, or has no name to know it by. What you copied lasts until you close the window, and has no name or icon.
- **Save** writes the template, and the panel shows it at once, on the page and in the folder it was, locked
  if it was. If its button to unlock it is gone, or cannot be got to with the panel locked, the panel is
  unlocked. Held keys are let go and loops stop. Until then the panel goes on with the one before.

**Nothing is lost by mistake.** Every change is undone and done again, with the buttons at the foot or with
`Ctrl+Z` and `Ctrl+Y`, also once it is saved; inside a field those keys are the field's. A button that comes
back has all it had, what this window does not show too. If you change the file by hand, what you did before is
no longer undone. **Discard** leaves the template as it is saved, and can be undone too. If something is wrong it
is said at once, at the foot and by its button, and it cannot be saved until it is mended.

Another template, closing the window and quitting Plinth ask first if there are changes: **Save**,
**Discard** or **Stay here**. If the panel changes by itself, because you go to a game or a display is
disconnected, you go on with yours: a line says which one you are changing and which one is on the panel.
Saving writes it, and the panel shows it when its turn comes. Without changes, you see the one on the panel.

**A template that comes with Plinth is not written.** What you change goes to a copy in **My templates**: the
foot of the window says its title before you save, `Night Shift 2`. The copy takes its place: it is the one you chose, also the
next time you open Plinth, and every application that used the other uses the copy. If the one you had chosen
is only waiting, for its display or for room, it is still your choice, and the copy stays in your templates.
If the list of applications cannot be read or written, the copy is saved all the same, and it says which ones go on with the other.

**The first picture makes a folder of a template that is a single file,** which has no place for one, and so does the
first colour, image or time of the drawing of a widget. It asks when you
save, and says how the folder will be called: as the file, unless that name does not do for a folder or there is one
called so. **Cancel** saves nothing, and your changes are still there.

It is the same template, with its title and its applications, and the file goes at the end. If the list of
applications cannot be written, or that it is the one you chose, the file stays, and it says so. Undoing takes the picture or the colour away, and the template is still
a folder. A picture you no longer use stays in it: Plinth deletes none of yours.

If the file changed outside Plinth since it was opened, or the `widget.yaml` of one of its widgets, nothing is written over
it, not even in the other one. Pick **Read it
again, without my changes**, or **Save mine in a copy**, which becomes the one you chose and leaves the
applications as they are.

In the file only what you changed is another: the comments, the order and the rest stay as they are. A
comment in the same line as something that goes, goes with it. If the change cannot be written so, nothing
is, and it says so. A template that uses the YAML signs `&` and `*` is shown, and is changed by hand.

If Windows lets Plinth write the `widget.yaml` and not the template, the first one goes back to what it was. If that cannot
be done either, it says which file is the new one: save again, and the rest is written.

If the computer goes off while it saves, the template opens all the same. What it was writing of a widget is left beside its
`widget.yaml`, in files called `.widget.yaml.plinth-new` and `.widget.yaml.plinth-old`, the second with what it said before. Plinth
does not count them, nor does it copy them with the template, and your next save takes them away, with what was written of an
image of that widget. If it was writing the template,
there is a `template.yaml.new` too, which stays: you can delete it.

### Applications

Give a game or an application a template of its own, and the panel shows it while you use that
application. When you leave it, or close it, the template you chose comes back.

- **Add application…** lists the programs you have open. Pick one, then its template; **Back** returns
  to the list. **Choose a file…** looks for a program that is not open. If the game is started from a
  launcher, add the game, not the launcher: open it first and pick it from the list.
- Change the template of an application in its row, or take the application out with **Remove**. If you
  are using it, the panel changes at once.
- An application has one template, and a template can go with several. It is known by the name of its
  program, so an update does not lose it.
- If the template cannot be shown, because it does not load or fit or is gone, the reason is under the
  application, and the panel keeps the one you chose.

What counts is the window that has the keyboard: with the game in sight on one display, a click on a
chat on another is leaving the game. The taskbar, the tray, the Start menu, `Alt+Tab`, the Game Bar,
the touch keyboard, locking the computer and Plinth's own windows do not count; the desktop and a
folder do. Something in front for less than half a second changes nothing.

When the template changes, held keys are let go and loops stop. **While the panel is locked, its
template does not change**, on its own or by hand; unlock it and it takes the one that goes with what
you are using.

**To use another template for a while**, pick it as always, in the tray or at the top of the window.
The panel asks before it changes anything, so nothing you have going stops: **Change** puts the new
one, and **Keep**, or a touch outside the question, leaves the one there is. What you change to stays
until you close that application, also if you leave it and come back; the next time you open it, it
has its own again. The template you chose for everything else does not change.

A template that comes back on its own is as you left it, on the same page and with the same folder
open, until you close Plinth or the display the panel is on is disconnected. One you pick by hand,
or have just given to an application, starts on its first page.

The list is kept on this computer, in `applications.json`, next to your settings; a template never
says which program it is for.

### Plugins

What a button can show besides its name. There is one, Performance Meter, which comes with Plinth: the load of
the processor or the memory in use, as a radar, a gauge or a bar. A template puts it on a button: see
[`widget`](templates.md#widget).

Its numbers say when it warns and when it sounds the alarm, for the processor and for the memory. Change them with
**−** and **+**, which go on while you hold them down, or write one and press `Enter`. One you were holding as the window,
or Plinth, closed is kept too. The panel changes at once, and
each number says whose it is:

- **Default**, as it comes.
- The name of the template, such as `From Night Shift`, when the one on the panel brings its own. Another template may say another thing.
- **Yours**, once you change it. It always wins, with any template, until you press `Back to 70`, which says the number
  that comes back.

The warning is always under the alarm. If your number crosses one that is not yours, yours stays and the other moves
next to it; its line says what it was.

Turn it off and its buttons stay where they are, with their name and a dash, and what they do still works. Your
numbers are there when you turn it on again.

If it fails three times in a row, Plinth turns it off. The panel says so once, and here you can read why. Turn it on to
try again.

Under the numbers are the templates that use it, yours and those of Plinth, and on how many keys.

What you change is kept on this computer, in `plugins.json`, next to your settings: installing another version keeps
it. If Plinth cannot understand that file it puts it aside, as `plugins.broken.json`, and starts with everything as it
comes. If another program has it as Plinth starts, this page says so, and everything is as it comes until the next change
here, which reads it again before anything is written.

## Using a touch screen

Plinth is meant for a small touch screen next to the main one, such as a bar display.

1. **Plug its USB cable into the PC,** not into a phone charger. The touch travels over that cable:
   on a charger the screen lights up but does not respond.
2. **Tell Windows which display the touch belongs to.** At first it belongs to the main one, so a
   touch moves the pointer there. Close Plinth, which would cover the screen Windows asks you to
   touch. Open **Tablet PC Settings** from the Start menu, then **Setup… → Touch input**, and touch
   the screen it names. Running `MultiDigiMon -touch` does the same.
3. **Open Plinth on that display:** click it in [Plinth settings](#where-the-panel-goes) and choose
   **Full screen** in **Show as**.
4. **Turn off Windows' three- and four-finger gestures** in *Settings → Bluetooth & devices → Touch*.
   With them on, three fingers on the panel minimise every window, the game included, and the touch
   never reaches Plinth.

With a finger:

- Several fingers on several buttons press each of them, as long as each press has ended before the
  next: a key takes a few milliseconds, and a sequence with waits can take up to 3 seconds. A press made
  meanwhile is dropped, unless the template lets it wait (`block_other_presses`). Several fingers on the
  same button press it once.
- Touching and holding never opens a menu.
- **The pointer goes back to where it was.** A touch moves the Windows pointer; before a tap's keys
  go out, Plinth puts it back where it was outside the panel. The game never sees it on the panel, so
  a `[@cursor]` macro aims where your mouse was.
- The mouse stays off the panel, so it does not wander onto it on its way down: see
  [Keep the mouse off the panel](#keep-the-mouse-off-the-panel).
- Pages slide and folders zoom even with Windows' **Animation effects** off. To follow that setting, or
  to fade instead, see [Animations](#animations).

## What Plinth never does

Plinth behaves like a hardware macro keypad, never like a bot:

1. **No key without a gesture.** Every keystroke starts with a person's gesture on the panel: a tap, a
   long press, a double tap, a finger held down. A gesture can fire a sequence, hold a key or repeat
   it, and what is held or repeated stops when the user stops it, and when the template changes, also
   on its own as you go to another application. Nothing is triggered by what happens in the game.
2. **It never acts on what it reads.** The panel shows data Plinth reads itself (the time, the CPU
   load, the memory in use) and may one day show data a game officially exposes. A reading only
   changes what a key displays and which keys its next tap sends; it never fires an action.
3. **It never touches the game.** Plinth does not read or change the game's memory and does not write
   its files. It only sends keys, as a keyboard would.
4. **Templates can only press keys and name launchers.** A template can describe panel actions, named
   game actions, literal keys, the name of a launcher, sequences of these and which of Plinth's
   readings to show. It never carries a command or a path to a program. What a launcher opens is yours,
   or comes with Plinth, and you can hide it. Templates are checked fully offline, so opening one never
   makes a network request.

## When something is not right

- **A template reads `name (invalid)`.** It does not load, or it does not fit the panel. Pick it and
  the panel shows a card with the reason, while it keeps the template it had. **Close** dismisses the
  card. How to fix it is in [Your own templates](your-templates.md#your-own-templates).
- **The card shows as Plinth starts.** Your last template does not load, so Plinth opened its default
  one.
- **Something covers the panel.** It stays above normal windows, and
  [sends them to the main display](#keep-windows-off-the-panel), but another window that stays on top can
  open over it and is left there, such as the search box some app opens when a button sends it `Ctrl+F`.
  Plinth neither moves it nor raises itself over it, since it would hide what the button just opened. Move
  or close it and the panel is there again.
- **A window is lost under the panel.** It is one Plinth cannot move, such as the Task Manager. Choose it with
  `Alt+Tab` and press `Win+Shift` and an arrow: see [Keep windows off the panel](#keep-windows-off-the-panel).
- **Plinth does not start.** Only one runs at a time: opening it again does nothing, and the new one
  closes at once, without a window or a second panel. If you see no panel, look in the Task Manager for
  a Plinth still running in the background, and end it.
- **The panel is a window on the main display.** The one you chose is not connected, or neither your
  template nor **Night Shift** fits it. See [Where the panel goes](#where-the-panel-goes).
