import { useState } from "react";

import { actionSummary, launcherName, onlyKey, withKey } from "../../actionSummary";
import type { EditAction, EditButton, EditTemplate, Launcher } from "../../adapters/panelApi";
import {
  destinations,
  EVERY,
  everyOf,
  firstKey,
  type Kind,
  kindOf,
  launched,
  macro,
  macroAs,
  modeOf,
  OF_PLINTH,
  pressed,
  stepsOf,
  toLaunch,
} from "../../buttonAction";
import { shownFace } from "../../buttonStates";
import { type Gesture, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";
import { Choices, Reasons } from "./Choices";
import { SelectField } from "./Fields";
import { KeyField } from "./KeyField";
import { PressMode } from "./PressMode";
import { StepList } from "./StepList";

export interface ActionPickerProps {
  template: EditTemplate;
  button: EditButton;
  gesture: Gesture;
  /** The state of the button that is chosen, or null for the button itself. */
  face?: number | null;
  /** The button in the text the draft is made of, whose states may come back with another tap. */
  before?: EditButton;
  launchers: Launcher[];
  disabled?: boolean;
  /** The step of its macro with something wrong, counting from 1. */
  faultyStep?: number | null;
  /** What the gesture does now, null for nothing. `join` says that it goes on with the change before. */
  onChange: (action: EditAction | null, join?: string) => void;
}

/** What a gesture of a button does, or one of its states: which kind of thing, and which one. */
export function ActionPicker({ template, button, gesture, face = null, before, launchers, disabled, faultyStep, onChange }: ActionPickerProps) {
  const say = useSay();
  const action = shownFace(button, face)[gesture];
  /** A key or a macro that was asked for and has nothing yet: what the gesture did stays until it has. */
  const [asked, setAsked] = useState<"keys" | "macro" | null>(null);
  const kind = asked ?? kindOf(action);
  const now = asked === null ? action : null;
  const app = (name: string): EditAction => ({ kind: "app", action: name });
  const reason = (one: EditAction | null) => {
    const why = whyNot(button, gesture, one, face, before);
    return why && say[why];
  };

  const ofPlinth = OF_PLINTH.map((one) => ({ ...one, why: reason(app(one.action)) }));
  const freeOfPlinth = ofPlinth.find(({ why }) => why === null);
  const firstLauncher = launchers.find(({ shown }) => shown) ?? launchers.at(0);
  const first = firstKey(action);
  const starts: Record<Kind, EditAction | null> = {
    keys: first === null ? null : pressed(first, "once"),
    macro: first === null ? null : macro(stepsOf(pressed(first, "once")), "once", EVERY.firstOfMacro),
    launch: firstLauncher === undefined ? null : toLaunch(firstLauncher.name),
    go: app("app.next_page"),
    plinth: app((freeOfPlinth ?? ofPlinth[0]).action),
  };
  const kinds: { value: Kind | null; name: string; why?: string | null }[] = [
    // Only one with a widget is something without a tap.
    ...(gesture === "tap" && button.widget == null ? [] : [{ value: null, name: say.nothing }]),
    { value: "keys", name: say.aKey },
    { value: "macro", name: say.aMacro },
    { value: "launch", name: say.openApp, why: starts.launch === null ? say.noLaunchers : reason(starts.launch) },
    { value: "go", name: say.goSomewhere, why: reason(starts.go) },
    { value: "plinth", name: say.ofPlinth, why: reason(starts.plinth) },
  ];
  const pick = (value: Kind | null) => {
    const isEmpty = (value === "keys" || value === "macro") && first === null;
    setAsked(isEmpty ? value : null);
    if (isEmpty) return;
    // What it did, when something was asked for and not given.
    if (value !== null && value === kindOf(action)) return;
    onChange(value === null ? null : starts[value]);
  };
  const target = action?.kind === "app" ? action.action : "";
  const places = destinations(template, say);
  return (
    <>
      <Choices
        name={say.does}
        options={kinds}
        chosen={action === null && asked === null ? null : (kind ?? undefined)}
        disabled={disabled}
        onChoose={pick}
      />
      {kind === null && action !== null && (
        <p className="editor-card__does">{actionSummary(action, template, say)}</p>
      )}
      {kind === "keys" && (
        <KeyField
          keys={onlyKey(now) ?? ""}
          disabled={disabled}
          onKeys={(keys) => {
            setAsked(null);
            onChange(now === null ? pressed(keys, "once") : withKey(now, keys));
          }}
        />
      )}
      {kind === "keys" && now !== null && (
        <PressMode
          button={button}
          gesture={gesture}
          face={face}
          action={now}
          modes={["once", "repeat", "hold", "loop"]}
          as={(mode, every) => pressed(onlyKey(now) ?? "", mode, every)}
          first={EVERY.first}
          disabled={disabled}
          onChange={onChange}
        />
      )}
      {kind === "macro" && (
        <StepList
          template={template}
          steps={stepsOf(now)}
          inLoop={modeOf(now) === "loop" || face !== null}
          faulty={faultyStep}
          disabled={disabled}
          onChange={(steps, join) => {
            setAsked(null);
            onChange(macro(steps, modeOf(now), everyOf(now) ?? EVERY.firstOfMacro), join);
          }}
        />
      )}
      {kind === "macro" && now !== null && (
        <PressMode
          button={button}
          gesture={gesture}
          face={face}
          action={now}
          modes={now.kind === "repeat" ? ["once", "repeat", "loop"] : ["once", "loop"]}
          as={(mode, every) => macroAs(now, mode, every)}
          first={EVERY.firstOfMacro}
          disabled={disabled}
          onChange={onChange}
        />
      )}
      {kind === "launch" && (
        <SelectField
          name={say.application}
          value={launched(action) ?? ""}
          disabled={disabled}
          onPick={(name) => onChange(toLaunch(name))}
        >
          {/* A select whose value is not in it would show another one as chosen. */}
          {!launchers.some(({ name }) => name === launched(action)) && (
            <option value={launched(action) ?? ""}>{launcherName(launched(action) ?? "", say)}</option>
          )}
          {launchers.map(({ name, shown }) => (
            <option key={name} value={name}>
              {shown ? launcherName(name, say) : say.notHere(launcherName(name, say))}
            </option>
          ))}
        </SelectField>
      )}
      {kind === "go" && (
        <SelectField name={say.whereTo} value={target} disabled={disabled} onPick={(name) => onChange(app(name))}>
          {!places.some((place) => place.action === target) && (
            <option value={target}>{actionSummary(action, template, say)}</option>
          )}
          {places.map((place) => (
            <option key={place.action} value={place.action}>
              {place.name}
            </option>
          ))}
        </SelectField>
      )}
      {kind === "plinth" && (
        <>
          <SelectField name={say.actionOfPlinth} value={target} disabled={disabled} onPick={(name) => onChange(app(name))}>
            {ofPlinth.map((one) => (
              <option key={one.action} value={one.action} disabled={one.why !== null}>
                {one.name(say)}
              </option>
            ))}
          </SelectField>
          <Reasons of={ofPlinth.map(({ why }) => why)} />
        </>
      )}
    </>
  );
}
