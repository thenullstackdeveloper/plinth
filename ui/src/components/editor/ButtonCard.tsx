import { useEffect, useId, useRef, useState } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditAction, EditButton, EditorImage, EditProblem, EditTemplate, Launcher, LooksDto, Reason } from "../../adapters/panelApi";
import { stateName, whyAbsent } from "../../buttonAction";
import type { NotDone, Size } from "../../buttonPlaces";
import { type Say, useSay } from "../../keyNames";
import { leaving } from "../../pagePlaces";
import { asSeen, type Told } from "../../store/editorStore";
import { ReasonText } from "../ReasonText";
import { WithNames } from "../WithNames";
import { useLanguage, useLanguageNames } from "../../texts";
import { ActionPicker } from "./ActionPicker";
import { ButtonIcon } from "./ButtonIcon";
import { CopyPaste } from "./CopyPaste";
import { calledAs } from "./EditorPanel";
import { type CardTab, GestureTabs } from "./GestureTabs";
import { GoneDialog } from "./GoneDialog";
import { LookPanel } from "./LookPanel";
import { Sign } from "./Signs";

export interface ButtonCardProps {
  template: EditTemplate;
  button: EditButton;
  image: EditorImage | undefined;
  /** The images there are, by their `pictureKey`. */
  images?: Record<string, EditorImage>;
  /** What a button can open. */
  launchers: Launcher[];
  /** The template as it is saved, when `template` may have changes. */
  saved?: EditTemplate | null;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** What is wrong with it. */
  problem?: (Reason & Partial<Pick<EditProblem, "gesture" | "step">>) | null;
  /** The button as it is after a change; `join` says that it goes on with the change before. */
  onChange: (button: EditButton, join?: string) => void;
  /** What was copied last, null for nothing yet. */
  copied?: EditAction | null;
  onCopy: (action: EditAction) => void;
  /** Why it was not taken away, moved, made of another size or duplicated. */
  refused?: Told | NotDone | null;
  onRemove: () => void;
  /** The folder that only it opens goes, and it with it. */
  onRemoveFolder?: (id: string) => void;
  onDuplicate?: () => void;
  onSize?: (size: Size) => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture?: (key: string, image: EditorImage) => void;
  /** How the buttons look, as Rust said last. */
  looks?: LooksDto | null;
  /** Whether the colour it has while it is touched is being chosen. */
  onTouched?: (isTouched: boolean) => void;
}

/** A language without its region: `en` for `en-GB`. */
const baseOf = (tag: string) => tag.split("-")[0];

/** Why something was not done, naming the button that is in the way. */
function whyNotDone({ why, by }: NotDone, { buttons }: EditTemplate, say: Say): string {
  const text = say[why];
  if (typeof text === "string") return text;
  const other = buttons.find(({ id }) => id === by);
  return text(other === undefined ? "" : calledAs(other, say));
}

/** A button, with what each of its gestures does and how, and how it looks, to change it. */
export function ButtonCard({
  template,
  button,
  image,
  images = {},
  launchers,
  saved,
  readOnly,
  problem = null,
  onChange,
  copied = null,
  onCopy,
  refused = null,
  onRemove,
  onRemoveFolder = () => {},
  onDuplicate = () => {},
  onSize = () => {},
  onPicture = () => {},
  looks = null,
  onTouched,
}: ButtonCardProps) {
  const say = useSay();
  const name = calledAs(button, say);
  const [tab, setTab] = useState<CardTab>("tap");
  const id = useId();
  const field = useRef<HTMLInputElement>(null);
  const language = useLanguage();
  const languageName = useLanguageNames();
  const isNameless = button.label.trim() === "" && button.tap === null;
  // A new one is written its name first.
  useEffect(() => {
    if (isNameless) field.current?.focus();
    // Only as it is drawn: the card of another button is another one.
  }, []);
  /** How many times something was pasted: what was being chosen gives way to it. */
  const [pasted, setPasted] = useState(0);
  const hasValue = button.shows && button.label.includes("{value}");
  /** The folder it was not taken away for, being the only way into it: with it, it can go. */
  const lost = refused !== null && "folder" in refused ? template.folders.find((folder) => folder.id === refused.folder) : undefined;
  const [asks, setAsks] = useState(false);
  // The question goes with it, and is not asked again on its own.
  if (asks && lost === undefined) setAsks(false);
  const going = asks && lost !== undefined ? leaving(template, { folder: lost.id }) : null;
  const absent = whyAbsent(button, launchers, say, saved);
  return (
    <section className="editor-card" aria-label={name}>
      <div className="editor__field editor-card__top">
        <ButtonIcon image={image} />
        <label htmlFor={id}>{say.name}</label>
        <input
          ref={field}
          id={id}
          type="text"
          className="editor__name"
          value={button.label}
          disabled={readOnly}
          aria-describedby={hasValue ? `${id}-value` : undefined}
          onChange={(event) => onChange({ ...button, label: event.target.value }, `name:${button.id}`)}
        />
        <span className="editor-card__tools">
          <button
            type="button"
            className="settings-window__button editor-card__tool"
            aria-label={say.duplicate}
            title={say.duplicate}
            disabled={readOnly}
            onClick={onDuplicate}
          >
            <Sign name="copy" />
          </button>
          <button
            type="button"
            className="settings-window__button editor-card__tool"
            aria-label={say.removeButton}
            title={say.removeButton}
            disabled={readOnly}
            onClick={onRemove}
          >
            <Sign name="remove" />
          </button>
        </span>
      </div>
      {hasValue && (
        <p id={`${id}-value`} className="editor__hint">
          {say.valueIs}
        </p>
      )}
      {button.labelLanguage !== null && baseOf(button.labelLanguage) !== baseOf(language) && (
        <p className="editor__hint">{say.notInYours(languageName(language), languageName(button.labelLanguage))}</p>
      )}
      {tab !== "look" && button.changesEveryLanguage && <p className="editor__hint">{say.keysByLanguage}</p>}
      {absent !== null && (
        <p className="editor__hint">
          <WithNames text={absent} />
        </p>
      )}
      <GestureTabs template={template} button={button} gesture={tab} onGesture={setTab}>
        {tab === "look" ? (
          <LookPanel
            button={button}
            images={images}
            readOnly={readOnly}
            onChange={onChange}
            onPicture={onPicture}
            onSize={onSize}
            looks={looks}
            onTouched={onTouched}
          />
        ) : (
          <>
            <ActionPicker
              key={`${tab}/${pasted}`}
              template={template}
              button={button}
              gesture={tab}
              launchers={launchers}
              disabled={readOnly}
              faultyStep={(problem?.gesture ?? tab) === tab ? problem?.step : null}
              onChange={(action, join) => onChange({ ...button, [tab]: action }, join)}
            />
            {tab === "longPress" && button.longPress !== null && (
              <p className="editor__hint">{say.longPressAt(template.longPressMs)}</p>
            )}
            {tab === "doubleTap" && button.doubleTap !== null && (
              <p className="editor__hint">{say.doubleTapWaits(template.doubleTapMs)}</p>
            )}
            <CopyPaste
              key={tab}
              template={template}
              button={button}
              gesture={tab}
              copied={copied}
              disabled={readOnly}
              onCopy={onCopy}
              onPaste={(action) => {
                setPasted(pasted + 1);
                onChange({ ...button, [tab]: action });
              }}
            />
          </>
        )}
      </GestureTabs>
      {button.faces.length > 0 && (
        <div className="editor-card__faces">
          <h3 id={`faces-${button.id}`}>{say.eachState}</h3>
          <ul aria-labelledby={`faces-${button.id}`}>
            {button.faces.map(({ value, label, tap }) => (
              <li key={value}>
                {stateName(value, say)}: {label !== null && `${label} — `}
                {actionSummary(tap ?? button.tap, template, say)}
              </li>
            ))}
          </ul>
        </div>
      )}
      {problem !== null && (
        <p className="editor__problem">
          <ReasonText reason={problem} />
        </p>
      )}
      {refused !== null && (
        <p className="editor__problem" role="alert">
          {"why" in refused ? whyNotDone(refused, template, say) : <ReasonText reason={asSeen(template, refused, say.folderWithoutName)} />}
        </p>
      )}
      {lost !== undefined && (
        <button type="button" className="settings-window__button page-card__delete" onClick={() => setAsks(true)}>
          <Sign name="remove" />
          {say.deleteFolder}
        </button>
      )}
      {asks && lost !== undefined && going !== null && !("why" in going) && (
        <GoneDialog
          template={template}
          target={{ folder: lost.id }}
          leaving={going}
          onDelete={() => {
            setAsks(false);
            onRemoveFolder(lost.id);
          }}
          onClose={() => setAsks(false)}
        />
      )}
    </section>
  );
}
