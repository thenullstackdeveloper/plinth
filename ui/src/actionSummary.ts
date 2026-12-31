import type { EditAction, EditStep, EditTemplate } from "./adapters/panelApi";
import { chordNames, type Say } from "./keyNames";
import { folderPath, pageName } from "./store/editorStore";

function chords(all: string[], say: Say): string {
  return all.map((chord) => chordNames(chord, say).join(" + ")).join(", ");
}

/** An application a button opens, as people call it: by the name of its launcher when Plinth has none. */
export function launcherName(name: string, say: Say): string {
  const known: Record<string, string> = say.launchers;
  return Object.hasOwn(known, name) ? known[name] : name;
}

/** What an action of the panel does. One this does not know is said as the template writes it. */
function appAction(action: string, template: EditTemplate, say: Say): string {
  const [name, target = ""] = action.split(":");
  switch (name) {
    case "app.next_page":
      return say.goTo(say.nextPage);
    case "app.prev_page":
      return say.goTo(say.prevPage);
    case "app.back":
      return say.goTo(say.back);
    case "app.home":
      return say.goTo(say.home);
    case "app.go_to_page":
      return say.goTo(say.page(pageName(template, null, target)));
    case "app.open_folder":
      return say.goTo(say.folder(folderPath(template, target, say.folderWithoutName)));
    case "app.launch":
      return say.open(launcherName(target, say));
    case "app.toggle_lock":
      return say.lock;
    case "app.toggle_mouse_guard":
      return say.mouse;
    case "app.switch_sidebar":
      return say.switchSide;
    case "app.quit":
      return say.quit;
    default:
      return action;
  }
}

/** What a step of a macro does. */
export function stepSummary(step: EditStep, template: EditTemplate, say: Say): string {
  switch (step.kind) {
    case "keys": {
      const keys = chords(step.keys, say);
      return step.holdMs === null ? keys : say.keyFor(keys, step.holdMs);
    }
    case "wait":
      return say.wait(step.ms);
    case "app":
      return appAction(step.action, template, say);
    case "other":
      return step.action;
  }
}

/** What a gesture does, in a line. */
export function actionSummary(action: EditAction | null, template: EditTemplate, say: Say): string {
  if (action === null) return say.nothing;
  const steps = (all: EditStep[]) =>
    say.steps(all.length, all.map((step) => stepSummary(step, template, say)).join(" → "));
  switch (action.kind) {
    case "keys":
      return chords(action.keys, say);
    case "steps":
      return steps(action.steps);
    case "hold":
      return say.held(chords([action.key], say));
    case "repeat":
      return say.repeated(chords(action.keys, say));
    case "loop": {
      const [only] = action.steps;
      const what = action.asKeys && only?.kind === "keys" ? chords(only.keys, say) : steps(action.steps);
      return say.looped(what, action.everyMs);
    }
    case "app":
      return appAction(action.action, template, say);
    case "other":
      return action.action;
  }
}

/** The one key of `action`, when it is a key and no more, however it is pressed. */
export function onlyKey(action: EditAction | null): string | null {
  const one = (keys: string[]) => (keys.length === 1 ? keys[0] : null);
  switch (action?.kind) {
    case "keys":
    case "repeat":
      return one(action.keys);
    case "hold":
      return action.key;
    case "loop": {
      const [step] = action.steps;
      return action.asKeys && step?.kind === "keys" ? one(step.keys) : null;
    }
    default:
      return null;
  }
}

/** `action` with `key` in place of its one key. */
export function withKey(action: EditAction, key: string): EditAction {
  switch (action.kind) {
    case "keys":
    case "repeat":
      return { ...action, keys: [key] };
    case "hold":
      return { ...action, key };
    case "loop":
      return { ...action, steps: [{ kind: "keys", keys: [key], holdMs: null }] };
    default:
      return action;
  }
}
