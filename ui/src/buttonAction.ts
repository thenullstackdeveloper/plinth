import { onlyKey } from "./actionSummary";
import type { EditAction, EditButton, EditStep, EditTemplate, Launcher } from "./adapters/panelApi";
import type { Say } from "./keyNames";
import { folderPath, pageName } from "./store/editorStore";

/**
 * What the card of a button offers: the kinds of action people tell apart, which are not those of the format,
 * and how a key is pressed. Each kind and each way is a row, so another one is one more.
 */

export type Kind = "keys" | "macro" | "launch" | "go" | "plinth";
export type PressMode = "once" | "repeat" | "hold" | "loop";

type AppAction = { action: string; name: (say: Say) => string };

/** What is of Plinth itself, in the order it is offered. */
export const OF_PLINTH: AppAction[] = [
  { action: "app.toggle_lock", name: (say) => say.lock },
  { action: "app.toggle_mouse_guard", name: (say) => say.mouse },
  { action: "app.switch_sidebar", name: (say) => say.switchSide },
  { action: "app.quit", name: (say) => say.quit },
];

const LAUNCH = "app.launch:";

/** The launcher `action` opens, or null. */
export const launched = (action: EditAction | null): string | null =>
  action?.kind === "app" && action.action.startsWith(LAUNCH) ? action.action.slice(LAUNCH.length) : null;

export const toLaunch = (name: string): EditAction => ({ kind: "app", action: LAUNCH + name });

/** Which kind `action` is; null for none and for one the editor does not know. */
export function kindOf(action: EditAction | null): Kind | null {
  if (action === null || action.kind === "other") return null;
  if (action.kind === "app") {
    if (launched(action) !== null) return "launch";
    return OF_PLINTH.some((one) => one.action === action.action) ? "plinth" : "go";
  }
  return onlyKey(action) === null ? "macro" : "keys";
}

export const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** Where a button can go: the next page and the like, the pages of the root and every folder. */
export function destinations(template: EditTemplate, say: Say): { action: string; name: string }[] {
  const pages = template.pages.flatMap(({ place }) =>
    place.kind === "page" && place.folder === null
      ? [{ action: `app.go_to_page:${place.page}`, name: say.page(pageName(template, null, place.page)) }]
      : [],
  );
  const folders = template.folders.map(({ id }) => ({
    action: `app.open_folder:${id}`,
    name: say.folder(folderPath(template, id, say.folderWithoutName)),
  }));
  return [
    { action: "app.next_page", name: say.nextPage },
    { action: "app.prev_page", name: say.prevPage },
    { action: "app.back", name: say.back },
    { action: "app.home", name: say.home },
    ...pages,
    ...folders,
  ].map(({ action, name }) => ({ action, name: capital(name) }));
}

/** How the key of `action` is pressed. */
export function modeOf(action: EditAction | null): PressMode {
  return action?.kind === "hold" || action?.kind === "repeat" || action?.kind === "loop" ? action.kind : "once";
}

/** The least time between two rounds, the most a file can say, and the one there is at first. */
export const EVERY = { least: 10, most: 4_294_967_295, first: 500, firstOfMacro: 1500 };

/** Every how long `action` goes again, if it does. */
export const everyOf = (action: EditAction | null): number | null =>
  action?.kind === "repeat" || action?.kind === "loop" ? action.everyMs : null;

/** `key` pressed as `mode` says. */
export function pressed(key: string, mode: PressMode, everyMs: number = EVERY.first): EditAction {
  switch (mode) {
    case "once":
      return { kind: "keys", keys: [key] };
    case "repeat":
      return { kind: "repeat", keys: [key], everyMs };
    case "hold":
      return { kind: "hold", key };
    case "loop":
      return { kind: "loop", steps: [{ kind: "keys", keys: [key], holdMs: null }], asKeys: true, everyMs };
  }
}

const oneKey = (key: string): EditStep => ({ kind: "keys", keys: [key], holdMs: null });

/** The steps of a macro. Several keys in a row, without steps, are one in each. */
export function stepsOf(action: EditAction | null): EditStep[] {
  if (action?.kind === "keys" || action?.kind === "repeat") return action.keys.map(oneKey);
  if (action?.kind === "loop" && action.asKeys) {
    return action.steps.flatMap((step) => (step.kind === "keys" ? step.keys.map(oneKey) : [step]));
  }
  return action?.kind === "steps" || action?.kind === "loop" ? action.steps : [];
}

/**
 * A macro of `steps`, once or on a loop. Several keys in a row can also go while the button is touched, but not
 * with a step of another kind among them.
 */
export function macro(steps: EditStep[], mode: PressMode, everyMs: number): EditAction {
  if (mode === "loop") return { kind: "loop", steps, asKeys: false, everyMs };
  const keys = steps.flatMap((step) => (step.kind === "keys" && step.holdMs === null ? step.keys : []));
  const areKeys = steps.every((step) => step.kind === "keys" && step.holdMs === null);
  return mode === "repeat" && areKeys ? { kind: "repeat", keys, everyMs } : { kind: "steps", steps };
}

/** The macro `action`, pressed in another way. One on a loop that goes on so keeps its steps as they are written. */
export const macroAs = (action: EditAction, mode: PressMode, everyMs: number): EditAction =>
  mode === "loop" && action.kind === "loop" ? { ...action, everyMs } : macro(stepsOf(action), mode, everyMs);

/** The first key `action` sends, to go on with it when it is changed for another kind; null without one. */
export function firstKey(action: EditAction | null): string | null {
  switch (action?.kind) {
    case "keys":
    case "repeat":
      return action.keys[0] ?? null;
    case "hold":
      return action.key;
    case "steps":
    case "loop": {
      const step = action.steps.find((one) => one.kind === "keys");
      return step?.kind === "keys" ? (step.keys[0] ?? null) : null;
    }
    default:
      return null;
  }
}

/**
 * Why the panel does not show `button` as it is in the draft; null when it does. Where it goes was looked at
 * in `saved`, so it says nothing of another place chosen since.
 */
export function whyAbsent(
  button: EditButton,
  launchers: Launcher[],
  say: Say,
  saved?: EditTemplate | null,
): string | null {
  const name = launched(button.tap);
  if (name !== null) {
    const known = launchers.find((one) => one.name === name);
    const isShown = known === undefined ? button.onPanel.kind !== "noLauncher" : known.shown;
    return isShown ? null : say.noLauncher(name);
  }
  if (button.onPanel.kind !== "leadsNowhere") return null;
  const before = saved?.buttons.find(({ id }) => id === button.id);
  const isTheSame = before === undefined || JSON.stringify(before.tap) === JSON.stringify(button.tap);
  return isTheSame ? say.leadsNowhere : null;
}

/** The state a button shows something in, as people say it; the template says `on`, `off`, `above 80` or `below 10`. */
export function stateName(value: string, say: Say): string {
  const [side, limit] = value.split(" ");
  if (limit !== undefined && side === "above") return say.stateAbove(limit);
  if (limit !== undefined && side === "below") return say.stateBelow(limit);
  if (value === "on") return say.stateOn;
  return value === "off" ? say.stateOff : value;
}
