// What the tests need of Windows and WebView2 cannot give: the window in front, a Notepad, and a
// real mouse and finger. `windows.ps1` does it. Points are in physical pixels of the screen.
import { execFile, spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const SCRIPT = fileURLToPath(new URL("windows.ps1", import.meta.url));

const windows = async (what, ...values) => {
  const { stdout } = await run(
    "powershell",
    ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", SCRIPT, what, ...values.map(String)],
    { timeout: 30_000, windowsHide: true },
  );
  return stdout.replace(/\r?\n$/, "");
};

/** Opens a Notepad and waits until it is the window in front. */
export async function openNotepad() {
  const { pid } = spawn("notepad.exe", { stdio: "ignore" });
  try {
    return { pid, hwnd: await windows("front", pid) };
  } catch (error) {
    await kill(pid);
    throw error;
  }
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

/** Minimizes the window `hwnd`, and gives the focus to nobody. */
export const minimize = (hwnd) => windows("minimize", hwnd);

/** Puts the window `hwnd` back where it was before it was minimized, without the focus. */
export const restore = (hwnd) => windows("restore", hwnd);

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
