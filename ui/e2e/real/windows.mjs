// What the tests need of Windows and WebView2 cannot give: the window in front, a Notepad and other
// windows to put there, and a real mouse and finger. `windows.ps1` does it. Points are in physical pixels of the screen.
import { execFile, spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const SCRIPT = fileURLToPath(new URL("windows.ps1", import.meta.url));

/** What PowerShell is given to do `what`. */
const asked = (what, ...values) => [
  "-NoProfile",
  "-NonInteractive",
  "-ExecutionPolicy",
  "Bypass",
  "-File",
  SCRIPT,
  what,
  ...values.map(String),
];

const windows = async (what, ...values) => {
  const { stdout } = await run("powershell", asked(what, ...values), { timeout: 30_000, windowsHide: true });
  return stdout.replace(/\r?\n$/, "");
};

/** Opens the program `exe` and waits until its window is the one in front. */
async function openProgram(exe) {
  const { pid } = spawn(exe, { stdio: "ignore" });
  try {
    return { pid, hwnd: await windows("front", pid) };
  } catch (error) {
    await kill(pid);
    throw error;
  }
}

/** Opens a Notepad and waits until it is the window in front. */
export const openNotepad = () => openProgram("notepad.exe");

/** Opens a Character Map, a second program, and waits until it is the window in front. */
export const openCharmap = () => openProgram("charmap.exe");

/** Opens a folder in a window of its own, in front, and gives that window. `closeWindow` closes it. */
export const openFolder = () => windows("open-folder");

/** Takes the folder `path` back from the Recycle Bin, where it was deleted to, and waits until it is there. */
export const undelete = (path) => windows("undelete", 0, "-Text", path);

/** Opens the properties of a file of the folder in the window `hwnd`, from that window and without the keyboard. */
export const openProperties = (hwnd) => windows("open-properties", hwnd);

/** Every window in view, a line each, with its class, its program and its place: for what a failure says. */
export const allWindows = () => windows("all-windows");

/** Asks the window `hwnd` to close, and waits until it has. */
export const closeWindow = (hwnd) => windows("close-window", hwnd);

/**
 * Waits for the dialog to choose a file that the process `pid` opens, and gives its window, `hwnd`, and
 * the one it belongs to, `owner`.
 */
export const fileDialog = async (pid) => JSON.parse(await windows("file-dialog", pid));

/** What the file dialog `hwnd` says of itself: its `title`, and `accept`, the button of Windows that accepts. */
export const dialogTexts = async (hwnd) => JSON.parse(await windows("dialog-texts", hwnd));

/** Writes `path` in the box of the file dialog `hwnd`, accepts it, and waits until it has closed. */
export const pickFile = (hwnd, path) => windows("pick-file", hwnd, "-Text", path);

/** Closes every dialog the process `pid` has open, if any. */
export const closeDialogs = (pid) => windows("close-dialogs", pid);

/** Whether the window `hwnd` is over `other`, whatever each covers. */
export const isAbove = async (hwnd, other) => (await windows("is-above", hwnd, other)) === "True";

/** Brings the window `hwnd` to the front, minimized or not, and waits until it is there. */
export const toFront = (hwnd) => windows("to-front", hwnd);

/** The window `other` in front for `ms`, and then `hwnd` again: from one process, since two take longer to start. */
export const glance = (other, hwnd, ms) => windows("glance", other, hwnd, ms);

/** Clicks the taskbar where it has nothing, and waits until it is the window in front. */
export const clickTaskbar = () => windows("click-taskbar");

/** Shows the desktop with Win+D, and waits until it is in front. Every window ends minimized. */
export const showDesktop = () => windows("show-desktop");

/** Opens the Start menu with its key, and waits until it is in front. */
export const openStart = () => windows("open-start");

/** Closes the Start menu with Escape, and waits until it is no longer in front. */
export const closeStart = () => windows("close-start");

/**
 * Alt+Tab with Alt held for `holdMs`: the list of windows stays open for that long. When it goes up
 * Windows brings another one. Gives the moments it went down and up, `from` and `to`, as `Date.now()` does.
 */
export const altTab = async ({ holdMs }) => JSON.parse(await windows("alt-tab", holdMs));

/** Presses the keys of `codes` together, each by its scan code (0xE0 as 0x100), and lets them go: the window in front gets them. */
export const chord = (...codes) => windows("chord", 0, "-Text", codes.join(","));

/**
 * Adds the keyboard `added` to Windows, which knows it as `pair` from then on. `on(hwnd)` puts it on the window `hwnd`,
 * which comes to the front, and `takeAway()` leaves Windows as it was.
 */
async function keyboard(added, pair) {
  const before = await windows("language-add", 0, "-Text", added);
  return {
    on: (hwnd) => windows("layout", hwnd, "-Text", pair),
    takeAway: () => windows("languages-back", 0, "-Text", before),
  };
}

/** That of Spain, with its language. */
export const spanishKeyboard = () => keyboard("es-ES", "040A0C0A");

/** The international one of the United States, where AltGr and the N type an ñ. */
export const internationalKeyboard = () => keyboard("en-US/0409:00020409", "F0010409");

/** Whether Windows has the key `code`, a virtual key, down. */
export const isKeyDown = async (code) => (await windows("key-down", code)) === "True";

/** What `entries`, each with the moment `at` it began, says from `from` to `to`: also the one there was at `from`. */
export const between = (entries, from, to) =>
  entries.filter((one, i) => one.at <= to && (entries[i + 1]?.at ?? Infinity) > from);

/**
 * Looks at the window in front all the time, until `stop()`. `now()` is the one there is, and
 * `seen(from, to)` every one there was between those moments: `at`, when it came, `hwnd`, `pid`,
 * its `program` in lower case, and its `kind`, the class of the window. Without a window, `hwnd` is "0".
 */
export async function watchFront() {
  // It ends by itself after five minutes, if whoever started it is gone.
  const child = spawn("powershell", asked("watch-front", 300), { stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
  let said = "";
  child.stderr.setEncoding("utf8").on("data", (text) => (said += text));
  const ended = once(child, "exit");
  ended.catch(() => {});
  const entries = [];
  const lines = createInterface({ input: child.stdout });
  lines.on("line", (line) => entries.push(JSON.parse(line)));
  const all = () => {
    if (child.exitCode !== null) throw new Error(`Nobody looks at the window in front any more: ${said}`);
    return entries;
  };
  const stop = async () => {
    child.kill();
    await ended;
  };
  await Promise.race([once(lines, "line"), ended]);
  if (entries.length === 0) throw new Error(`The window in front cannot be watched: ${said}`);
  return { now: () => all().at(-1), seen: (from, to = Date.now()) => between(all(), from, to), stop };
}

/** The text written in the Notepad `hwnd`. */
export const notepadText = (hwnd) => windows("text", hwnd);

/** The window in front. */
export const foreground = () => windows("foreground");

/** Where the pointer of the mouse is, as `x,y`. */
export const cursor = () => windows("cursor");

/** A click of the mouse. */
export const click = (x, y) => windows("click", x, y);

/** A finger down for `ms`. */
export const touch = (x, y, ms) => windows("finger", x, y, x, ms);

/** A finger that goes from `x1` to `x2` in `ms`. */
export const swipe = (x1, y, x2, ms) => windows("finger", x1, y, x2, ms);

/** The size of the main display, in pixels. */
export const resolution = async () => JSON.parse(await windows("resolution"));

/** Changes the size of the main display to one it has. Windows forgets it when the session ends. */
export const setResolution = (width, height) => windows("set-resolution", width, height);

/** What the monitors say they are called, those that say it. */
export const monitorNames = async () => JSON.parse(await windows("monitor-names"));

/** Where the window `hwnd` is and what it takes, frame included. */
export const windowSize = async (hwnd) => JSON.parse(await windows("window-size", hwnd));

/** Gives the window `hwnd` another size, frame included, as dragging its corner does. */
export const resize = (hwnd, width, height) => windows("resize", hwnd, width, height);

/**
 * Puts the window `hwnd` at `x`,`y` with that size, without the focus and without raising it, and looks at it for `ms`
 * from the same process, since another takes longer to start than a window to be moved. Gives where it was `put`, where
 * it is `now`, and, if somebody moved it, how long `after` and `at` which moment, as `Date.now()` does, or null.
 */
export const put = async (hwnd, { x, y, width, height }, ms) =>
  JSON.parse(await windows("put", hwnd, x, y, width, height, ms));

/**
 * Gives the main display the size `size`, one it has, and does what `put` does right after. Gives what `put` gives, and the
 * moment it was about to change, `changing`, as `Date.now()` does.
 */
export const putResized = async (hwnd, { x, y, width, height }, ms, size) =>
  JSON.parse(await windows("put-resized", hwnd, x, y, width, height, ms, "-Text", `${size.width}x${size.height}`));

/**
 * Drags the window `hwnd` by its title until its corner is at `x`,`y`, holds it there with the button down for `hold`,
 * drops it and looks at it for `ms` more. Gives where it was `held`, whether it `strayed` before it was dropped, where it is
 * `now`, and how long `after` the drop somebody moved it, or null.
 */
export const drag = async (hwnd, { x, y }, { hold, ms }) => JSON.parse(await windows("drag", hwnd, x, y, hold, ms));

/** Takes the title of the window `hwnd` away, and leaves it a border to size it by. */
export const bare = (hwnd) => windows("bare", hwnd);

/** Pins the window `hwnd` always on top, without the focus. */
export const pin = (hwnd) => windows("pin", hwnd);

/** The window of the taskbar. */
export const taskbar = () => windows("taskbar");

/** Switches the displays off, as Windows does after a while. Anything pressed switches them on. */
export const screensOff = () => windows("screens-off");

/** Switches the displays on. */
export const screensOn = () => windows("screens-on");

/**
 * A finger down for `ms`, with the displays switched off `after` ms from when it went down: from
 * the same process, since another takes longer to start than a long press.
 */
export const touchAndScreensOff = (x, y, ms, after) => windows("finger-screens-off", x, y, ms, after);

/** The window of the panel of the Plinth `pid`. */
export const panelWindow = (pid) => windows("panel", pid);

/** Whether the panel of the Plinth `pid` is in view, minimized or not. Fails if it has no window for it at all. */
export const panelIsVisible = async (pid) => (await windows("panel-visible", pid)) === "True";

/**
 * The window of the settings of the Plinth `pid` once it is in view, whatever language its title is in; or, given a `title`, the one
 * called so. It fails after five seconds without it.
 */
export const settingsWindow = (pid, title = "") => windows("settings-window", pid, ...(title === "" ? [] : ["-Text", title]));

/** Minimizes the window `hwnd`, and gives the focus to nobody. */
export const minimize = (hwnd) => windows("minimize", hwnd);

/** Puts the window `hwnd` back where it was before it was minimized, without the focus. */
export const restore = (hwnd) => windows("restore", hwnd);

/** Maximizes the window `hwnd`, or puts it back as it was with `on` false, as the button of its title does. */
export const maximize = (hwnd, on = true) => windows(on ? "maximize" : "unmaximize", hwnd);

/**
 * How the window `title` of the process `pid` opens once `open()` asks for it, until `ms` after it is in view: each thing that
 * changes in it, with when, whether it is in view and its place, in physical pixels.
 */
export async function watchOpening(pid, title, open, ms) {
  const child = spawn("powershell", asked("watch-opening", pid, ms, "-Text", title), { stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
  let said = "";
  child.stderr.setEncoding("utf8").on("data", (text) => (said += text));
  const ended = once(child, "exit");
  ended.catch(() => {});
  const entries = [];
  const lines = createInterface({ input: child.stdout });
  lines.on("line", (line) => entries.push(JSON.parse(line)));
  const read = once(lines, "close");
  await Promise.race([once(lines, "line"), ended]);
  if (entries.length === 0) throw new Error(`The window cannot be watched: ${said}`);
  await open();
  await ended;
  await read;
  return entries.slice(1);
}

/** Whether the window `hwnd` is minimized. */
export const isMinimized = async (hwnd) => (await windows("minimized", hwnd)) === "True";

/** Locks the session for real. Nothing can be pressed after it, and nothing here unlocks it. */
export const lockSession = () => windows("lock-session");

/** What Windows calls a session that is locked, and one that is unlocked. */
export const LOCKED = 7;
export const UNLOCKED = 8;

/**
 * Tells the Plinth `pid` that `event` happened to the session, as Windows does, and waits until it
 * has heard. The session stays as it is. Fails if that Plinth is not listening.
 */
export const tellSession = (pid, event) => windows("tell-session", pid, event);

/** A finger down for `ms`, with `tellSession(pid, event)` `after` ms from when it went down, from the same process too. */
export const touchAndTellSession = (x, y, ms, after, pid, event) =>
  windows("finger-tell-session", x, y, ms, after, pid, event);

export function isRunning(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/** Ends `pid` and every process under it, by force. One already gone is fine. */
export async function kill(pid) {
  await run("taskkill", ["/F", "/T", "/PID", String(pid)]).catch((error) => {
    if (isRunning(pid)) throw error;
  });
}

/**
 * The process `pid` of `all` and every one under it. Windows gives the number of a process that
 * ended to a new one, and its orphans keep that number as their parent: a child is one that
 * started after its parent, or it is somebody else's.
 */
export function descendants(all, pid) {
  const found = all.filter((one) => one.pid === pid);
  for (const parent of found) {
    found.push(
      ...all.filter((one) => one.parent === parent.pid && one.started >= parent.started && !found.includes(one)),
    );
  }
  return found.map(({ pid: id, name }) => ({ pid: id, name }));
}

/** `pid` and every process under it. */
export const processTree = async (pid) => descendants(JSON.parse(await windows("processes")), pid);

/** The TCP ports the processes `pids` listen on. */
export async function listeningPorts(pids) {
  const all = JSON.parse(await windows("ports"));
  return all.filter((one) => pids.includes(one.pid)).map((one) => one.port);
}
