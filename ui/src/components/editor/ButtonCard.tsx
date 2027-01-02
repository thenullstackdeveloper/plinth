import { useEffect, useId, useRef, useState } from "react";

import type { EditAction, EditButton, EditFace, EditorImage, EditProblem, EditTemplate, Launcher, LooksDto, Reason, WidgetCardDto } from "../../adapters/panelApi";
import { whyAbsent } from "../../buttonAction";
import type { NotDone, Size } from "../../buttonPlaces";
import { changedFace, faceOf, hasOwn, isOnOfTemplate, isPanelToggle, shownFace, stateCalled, statesOf, withTap } from "../../buttonStates";
import type { Gesture } from "../../editorRules";
import { type Say, useSay } from "../../keyNames";
import { leaving } from "../../pagePlaces";
import { asSeen, placeKey, type Told } from "../../store/editorStore";
import { canBeWidget, cardOf, keysWith, lookOfWidget, partsOf, toWidget, withoutParts, withPart } from "../../widgets";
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
import { StateTabs } from "./StateTabs";
import { ToWidget } from "./ToWidget";
import { WidgetPanel } from "./WidgetPanel";
import { WidgetParts } from "./WidgetParts";

export interface ButtonCardProps {
  template: EditTemplate;
  button: EditButton;
  /** The state of the button that is seen and changed, by its place; null for the button itself. */
  face?: number | null;
  onFace?: (face: number | null) => void;
  /** What a state had for a name the last time it had none of its own since the template was opened, if it was so. */
  lastEmptyName?: (face: number) => string | null | undefined;
  image: EditorImage | undefined;
  /** The images there are, by their `pictureKey`. */
  images?: Record<string, EditorImage>;
  /** What a button can open. */
  launchers: Launcher[];
  /** The template as it is saved, when `template` may have changes. */
  saved?: EditTemplate | null;
  /** The button, or the one it is a copy of, in the text the draft is made of; none for a new one. */
  before?: EditButton;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** What is wrong with it. */
  problem?: (Reason & Partial<Pick<EditProblem, "face" | "gesture" | "step">>) | null;
  /** The button as it is after a change; `join` says that it goes on with the change before. */
  onChange: (button: EditButton, join?: string) => void;
  /** What else of the template is changed from it: what it writes of the look of its widget. */
  onTemplate?: (change: (template: EditTemplate) => EditTemplate, join?: string) => void;
  /** What was copied last, null for nothing yet. */
  copied?: EditAction | null;
  /** What the pages and the folders it leads to are called, if it is of another template. */
  copiedPlaces?: Record<string, string | null> | null;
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
  /** The widgets there are. */
  widgets?: WidgetCardDto[];
  /** How the buttons look, as Rust said last. */
  looks?: LooksDto | null;
  /** Whether it could not be said how they look now: `looks` is what there was before. */
  looksFailed?: boolean;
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

/** What the state `face` of `button` has for a name once it is empty, by `saved`: `""` if it was so there, or null. */
function savedName(saved: EditTemplate | null | undefined, { id, copyOf }: EditButton, face: number): string | null {
  const before = saved?.buttons.find((one) => one.id === (copyOf ?? id));
  return before?.faces[face]?.label === "" ? "" : null;
}

/**
 * A button, with what each of its gestures does and how, and how it looks, to change it. One with states has them
 * over that, and what is seen and changed is of the one that is chosen.
 */
export function ButtonCard({
  template,
  button,
  face = null,
  onFace = () => {},
  lastEmptyName = () => undefined,
  image,
  images = {},
  launchers,
  saved,
  before,
  readOnly,
  problem = null,
  onChange,
  onTemplate = () => {},
  copied = null,
  copiedPlaces = null,
  onCopy,
  refused = null,
  onRemove,
  onRemoveFolder = () => {},
  onDuplicate = () => {},
  onSize = () => {},
  onPicture = () => {},
  widgets = [],
  looks = null,
  looksFailed = false,
  onTouched,
}: ButtonCardProps) {
  const say = useSay();
  /** The button as it is seen now, and what its state has of its own. */
  const shown = shownFace(button, face);
  const own = face === null ? null : faceOf(button, face);
  const states = statesOf(button, say);
  // It is the same card in every state.
  const name = calledAs(button, say);
  const hasWidget = button.widget != null;
  const [chosenTab, setTab] = useState<CardTab>(hasWidget ? "widget" : "tap");
  // One that was made a widget may be undone, and done again.
  const tab = chosenTab === "widget" && !hasWidget ? "tap" : chosenTab;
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
  const hasValue = button.shows && !hasWidget && shown.label.includes("{value}");
  /** The language of the name that is changed, if it is another one. */
  const nameLanguage = own === null || own.label !== null ? shown.labelLanguage : null;
  /** The states that go on with the button. */
  const others = states.filter((one) => one.face !== null);
  const alsoChanges = isOnOfTemplate(button) ? say.alsoButColours : say.alsoChanges;
  const tabs = useRef<HTMLElement>(null);
  const focusTab = () => tabs.current?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus();
  /** Whether it was made a widget just now: what was pressed went with it, and its tab has the focus. */
  const isConverted = useRef(false);
  useEffect(() => {
    if (hasWidget && isConverted.current) focusTab();
    isConverted.current = false;
  }, [hasWidget]);
  /** The widget a text becomes. */
  const [first] = widgets;
  /** The button as it was left without its look while it was on: once it is another one, it is no longer said. */
  const [left, setLeft] = useState<EditButton | null>(null);
  const tapped = (action: EditAction | null): EditButton => {
    const next = withTap(button, action, before);
    const isLost = isPanelToggle(button.tap) && button.faces.some(hasOwn) && JSON.stringify(next.faces) !== JSON.stringify(button.faces);
    if (isLost) setLeft(next);
    return next;
  };
  const change = (face: number | null, shown: Partial<EditFace>) => changedFace(button, face, shown, before);
  /** Two changes go on with each other only in the same gesture and the same state. */
  const put = (gesture: Gesture, action: EditAction | null, join?: string) =>
    onChange(
      face !== null ? change(face, { tap: action }) : gesture === "tap" ? tapped(action) : { ...button, [gesture]: action },
      join && `${button.id}/${face ?? ""}/${gesture}/${join}`,
    );
  const writeName = (value: string) => {
    let label: string | null = value;
    if (own !== null && face !== null) {
      // Without a name of its own, a state has that of the button; one that is empty in the file goes on so.
      if (value.trim() === "") {
        const last = lastEmptyName(face);
        label = last === undefined ? savedName(saved, button, face) : last;
      }
    }
    onChange(change(face, { label }), `name:${button.id}:${face ?? ""}`);
  };
  /** What Rust says has only the number of the state. */
  const faultyState = stateCalled(button, problem?.face ?? null, say);
  /** The folder it was not taken away for, being the only way into it: with it, it can go. */
  const lost = refused !== null && "folder" in refused ? template.folders.find((folder) => folder.id === refused.folder) : undefined;
  const [asks, setAsks] = useState(false);
  // The question goes with it, and is not asked again on its own.
  if (asks && lost === undefined) setAsks(false);
  const going = asks && lost !== undefined ? leaving(template, { folder: lost.id }) : null;
  const page = template.pages.find(({ place }) => placeKey(place) === placeKey(button.place));
  const absent = whyAbsent(button, launchers, say, saved);
  const card = button.widget == null ? undefined : cardOf(widgets, button.widget);
  const look = button.widget == null || card === undefined ? undefined : lookOfWidget(card, button.widget);
  return (
    <section ref={tabs} className="editor-card" aria-label={name}>
      <div className="editor__field editor-card__top">
        <ButtonIcon image={image} />
        <label htmlFor={id}>{say.name}</label>
        <input
          ref={field}
          id={id}
          type="text"
          className="editor__name"
          value={own === null ? button.label : (own.label ?? "")}
          placeholder={own === null ? undefined : own.label === null ? button.label : say.emptyName}
          disabled={readOnly}
          aria-describedby={hasValue ? `${id}-value` : undefined}
          onChange={(event) => writeName(event.target.value)}
        />
        {own !== null && (
          <button
            type="button"
            className="settings-window__button editor-card__tool"
            aria-label={say.backToItsName}
            title={say.backToItsName}
            disabled={readOnly || own.label === null}
            onClick={() => {
              // With nothing left to go back from it is off, and the focus would be nowhere.
              field.current?.focus();
              onChange(change(face, { label: null }));
            }}
          >
            <Sign name="back" />
          </button>
        )}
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
      {nameLanguage !== null && baseOf(nameLanguage) !== baseOf(language) && (
        <p className="editor__hint">{say.notInYours(languageName(language), languageName(nameLanguage))}</p>
      )}
      {tab !== "look" && tab !== "widget" && own === null && button.changesEveryLanguage && <p className="editor__hint">{say.keysByLanguage}</p>}
      {absent !== null && (
        <p className="editor__hint">
          <WithNames text={absent} />
        </p>
      )}
      {first !== undefined && canBeWidget(button) && (
        <ToWidget
          button={button}
          readOnly={readOnly}
          onConvert={() => {
            isConverted.current = true;
            setTab("widget");
            onChange(toWidget(button, first));
          }}
        />
      )}
      {states.length > 0 && (
        <div className="editor-card__states">
          <StateTabs states={states} chosen={face} onChoose={onFace} />
          {own === null && (
            <p className="editor__hint">{others.length === 1 ? alsoChanges(others[0].name) : say.alsoChangesAll}</p>
          )}
        </div>
      )}
      <GestureTabs template={template} button={button} face={face} gesture={tab} onGesture={setTab}>
        {tab === "widget" ? (
          <WidgetPanel button={button} card={card} readOnly={readOnly} onChange={onChange}>
            {card !== undefined && look !== undefined && (
              <WidgetParts
                // What is being chosen of a look is not for another one.
                key={look.id}
                card={card}
                look={look}
                parts={partsOf(template, card, look)}
                colours={looks?.widgetColours?.[button.id]}
                keys={keysWith(template, card, look)}
                images={images}
                readOnly={readOnly}
                onPart={(part, value, join) => onTemplate((template) => withPart(template, card, look, part, value), join)}
                onAllBack={() => onTemplate((template) => withoutParts(template, card, look))}
                onPicture={onPicture}
              />
            )}
          </WidgetPanel>
        ) : tab === "look" ? (
          <LookPanel
            // What is being chosen in a state is not for another one.
            key={face}
            button={button}
            face={face}
            before={before}
            images={images}
            readOnly={readOnly}
            onChange={onChange}
            onPicture={onPicture}
            onSize={onSize}
            looks={looks}
            onTouched={onTouched}
            // What is behind the sidebar is only that of the panel, and Rust says when it matters.
            isOverBackground={button.place.kind === "page" && (page?.background ?? template.background ?? template.panelBackground) !== null}
          />
        ) : (
          <>
            <ActionPicker
              key={`${tab}/${face}/${pasted}`}
              template={template}
              button={button}
              gesture={tab}
              face={face}
              before={before}
              launchers={launchers}
              disabled={readOnly}
              faultyStep={(problem?.gesture ?? tab) === tab && (problem?.face ?? null) === face ? problem?.step : null}
              onChange={(action, join) => put(tab, action, join)}
            />
            {own !== null && own.tap === null && <p className="editor__hint">{say.sendsAsButton}</p>}
            {tab === "longPress" && button.longPress !== null && (
              <p className="editor__hint">{say.longPressAt(template.longPressMs)}</p>
            )}
            {tab === "doubleTap" && button.doubleTap !== null && (
              <p className="editor__hint">{say.doubleTapWaits(template.doubleTapMs)}</p>
            )}
            <CopyPaste
              key={`${tab}/${face}`}
              template={template}
              button={button}
              gesture={tab}
              face={face}
              before={before}
              copied={copied}
              places={copiedPlaces}
              disabled={readOnly}
              onCopy={onCopy}
              onPaste={(action) => {
                setPasted(pasted + 1);
                put(tab, action);
              }}
              onBack={
                own === null || own.tap === null
                  ? undefined
                  : () => {
                      setPasted(pasted + 1);
                      // What was pressed goes away, and the focus would be nowhere.
                      focusTab();
                      put(tab, null);
                    }
              }
            />
          </>
        )}
      </GestureTabs>
      {/* There before it says anything: a screen reader only reads what comes into it. */}
      <p className="editor-card__said" role="status">
        {[left === button && say.losesOn, looksFailed && say.looksFailed].filter(Boolean).join(" ")}
      </p>
      {problem !== null && (
        <p className="editor__problem">
          {faultyState !== null && `${faultyState}: `}
          <ReasonText reason={problem} />
        </p>
      )}
      {refused !== null && (
        <div className="editor-card__refused">
          <p className="editor__problem" role="alert">
            {"why" in refused ? whyNotDone(refused, template, say) : <ReasonText reason={asSeen(template, refused, say.folderWithoutName)} />}
          </p>
          {/* Beside it: under it, a card with everything to say has no room. */}
          {lost !== undefined && (
            <button type="button" className="settings-window__button page-card__delete" onClick={() => setAsks(true)}>
              <Sign name="remove" />
              {say.deleteFolder}
            </button>
          )}
        </div>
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
