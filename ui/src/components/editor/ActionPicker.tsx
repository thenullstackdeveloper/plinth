import { type ReactNode, useId, useState } from "react";

import { actionSummary, launcherName, onlyKey, withKey } from "../../actionSummary";
import type { EditAction, EditButton, EditTemplate, Launcher } from "../../adapters/panelApi";
import { destinations, firstKey, type Kind, kindOf, launched, OF_PLINTH, pressed, toLaunch } from "../../buttonAction";
import { type Gesture, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";
import { Choices, Reasons } from "./Choices";
import { KeyField } from "./KeyField";
import { PressMode } from "./PressMode";

export interface ActionPickerProps {
  template: EditTemplate;
  button: EditButton;
  gesture: Gesture;
  launchers: Launcher[];
  disabled?: boolean;
  /** What the gesture does now, null for nothing. `join` says that it goes on with the change before. */
  onChange: (action: EditAction | null, join?: string) => void;
}

/** One thing among several, with its name before it. */
function Field({ name, value, disabled, onPick, children }: {
  name: string;
  value: string;
  disabled?: boolean;
  onPick: (value: string) => void;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className="editor__field">
      <label htmlFor={id}>{name}</label>
      <select
        id={id}
        className="settings-window__select"
        value={value}
        disabled={disabled}
        onChange={(event) => onPick(event.target.value)}
      >
        {children}
      </select>
    </div>
  );
}

/** What a gesture of a button does: which kind of thing, and which one. */
export function ActionPicker({ template, button, gesture, launchers, disabled, onChange }: ActionPickerProps) {
  const say = useSay();
  const action = button[gesture];
  /** Whether a key was asked for and there is none yet: what the gesture did stays until there is. */
  const [isWaiting, setWaiting] = useState(false);
  const kind = isWaiting ? "keys" : kindOf(action);
  const key = isWaiting ? "" : onlyKey(action);
  const app = (name: string): EditAction => ({ kind: "app", action: name });
  const reason = (one: EditAction | null) => {
    const why = whyNot(button, gesture, one);
    return why && say[why];
  };

  const ofPlinth = OF_PLINTH.map((one) => ({ ...one, why: reason(app(one.action)) }));
  const freeOfPlinth = ofPlinth.find(({ why }) => why === null);
  const firstLauncher = launchers.find(({ shown }) => shown) ?? launchers.at(0);
  const starts: Record<Exclude<Kind, "macro">, EditAction | null> = {
    keys: pressed(firstKey(action) ?? "", "once"),
    launch: firstLauncher === undefined ? null : toLaunch(firstLauncher.name),
    go: app("app.next_page"),
    plinth: app((freeOfPlinth ?? ofPlinth[0]).action),
  };
  const kinds: { value: Kind | null; name: string; why?: string | null }[] = [
    ...(gesture === "tap" ? [] : [{ value: null, name: say.nothing }]),
    { value: "keys", name: say.aKey },
    ...(kind === "macro" ? [{ value: "macro" as const, name: say.aMacro }] : []),
    { value: "launch", name: say.openApp, why: starts.launch === null ? say.noLaunchers : reason(starts.launch) },
    { value: "go", name: say.goSomewhere, why: reason(starts.go) },
    { value: "plinth", name: say.ofPlinth, why: reason(starts.plinth) },
  ];
  const pick = (value: Kind | null) => {
    const isNewKey = value === "keys" && firstKey(action) === null;
    setWaiting(isNewKey);
    if (isNewKey || value === "macro") return;
    // What it did, when a key was asked for and not given.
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
        chosen={action === null && !isWaiting ? null : (kind ?? undefined)}
        disabled={disabled}
        onChoose={pick}
      />
      {(kind === "macro" || (kind === null && action !== null)) && (
        <p className="editor-card__does">{actionSummary(action, template, say)}</p>
      )}
      {kind === "keys" && (
        <KeyField
          keys={key ?? ""}
          disabled={disabled}
          onKeys={(keys) => {
            setWaiting(false);
            onChange(isWaiting || action === null ? pressed(keys, "once") : withKey(action, keys));
          }}
        />
      )}
      {kind === "keys" && !isWaiting && action !== null && (
        <PressMode button={button} gesture={gesture} action={action} disabled={disabled} onChange={onChange} />
      )}
      {kind === "launch" && (
        <Field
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
        </Field>
      )}
      {kind === "go" && (
        <Field name={say.whereTo} value={target} disabled={disabled} onPick={(name) => onChange(app(name))}>
          {!places.some((place) => place.action === target) && (
            <option value={target}>{actionSummary(action, template, say)}</option>
          )}
          {places.map((place) => (
            <option key={place.action} value={place.action}>
              {place.name}
            </option>
          ))}
        </Field>
      )}
      {kind === "plinth" && (
        <>
          <Field name={say.actionOfPlinth} value={target} disabled={disabled} onPick={(name) => onChange(app(name))}>
            {ofPlinth.map((one) => (
              <option key={one.action} value={one.action} disabled={one.why !== null}>
                {one.name(say)}
              </option>
            ))}
          </Field>
          <Reasons of={ofPlinth.map(({ why }) => why)} />
        </>
      )}
    </>
  );
}
