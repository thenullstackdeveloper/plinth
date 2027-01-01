import { type MouseEvent, type ReactNode, useCallback, useEffect, useId, useRef, useState } from "react";

import {
  type ContrastFailure,
  type Display,
  type DisplaySettings,
  type KeySize,
  type LanguageSettings,
  type LayoutMode,
  type MotionMode,
  type MovingPictures,
  type Reason,
  type SidebarSide,
  displaySettings,
  languageSettings,
  listDisplays,
  onPanelChanged,
  onSettingsChanged,
  reasonOf,
  setDisplaySettings,
  setKeySize,
  setLanguage,
  setLayout,
  setKeepMouseOff,
  setKeepWindowsOff,
  setMotion,
  setMovingPictures,
  setPanelOnScreen,
  setSidebarSide,
  templateChecks,
  type LanguageCheck,
  type TemplateCheck,
  type WidgetCheck,
} from "../adapters/panelApi";
import { contrastSaid } from "../contrast";
import { mainDisplay } from "../displayMap";
import { type Texts, useLanguageNames, useNumbers, useTexts } from "../texts";
import { DisplayMap } from "./DisplayMap";
import { PanelMiniature } from "./PanelMiniature";

/** The room the small panel has, under the map. */
const MINIATURE = { width: 380, height: 132 };

/** The choices of each setting, in the order they are shown: how each is called is a text. */
const WHOLE_DISPLAY = [true, false];
const KEY_SIZES: KeySize[] = ["small", "medium", "large"];
const LAYOUTS: LayoutMode[] = ["fill", "fixed"];
const SIDEBAR_SIDES: SidebarSide[] = ["left", "right"];
const MOTIONS: MotionMode[] = ["always", "system", "reduced"];
const MOVING_PICTURES: MovingPictures[] = ["quality", "balanced", "performance"];

/**
 * What `Key size` means now, in one line: that `Fill screen` does not count it, that the template
 * sets its own, or which sizes are too big for the panel and what happens to the saved one if it is
 * one of them.
 */
function keySizeLine(
  { layout, keySize, keysThatFit, templateSetsKeys }: DisplaySettings,
  texts: Texts["settings"]["keySize"],
): string {
  if (layout === "fill") return texts.onlyFixed;
  if (templateSetsKeys) return texts.byTemplate;
  if (keysThatFit.includes("large")) return texts.any;
  const waits = !keysThatFit.includes(keySize);
  if (keysThatFit.includes("medium")) return waits ? texts.notLargeNow : texts.notLarge;
  if (!waits) return texts.onlySmall;
  return keySize === "medium" ? texts.notMediumNow : texts.notLargeNorMediumNow;
}

/** What the chosen way to move does. */
function motionLine(motion: MotionMode, texts: Texts["settings"]["motion"]): string {
  return { always: texts.alwaysHint, system: texts.systemHint, reduced: texts.reducedHint }[motion];
}

/** What the chosen way to move the pictures does. */
function movingPicturesLine(moving: MovingPictures, texts: Texts["settings"]["movingPictures"]): string {
  return { quality: texts.qualityHint, balanced: texts.balancedHint, performance: texts.performanceHint }[moving];
}

/**
 * Reads the settings again every time the panel changes or a press on it
 * changes a setting shown here (its mouse button, or its side), and stops
 * listening when the view goes. A subscription that resolves after that is
 * stopped as soon as it does.
 */
function useSettingsChanges(read: () => void) {
  useEffect(() => {
    let gone = false;
    const stops: (() => void)[] = [];
    for (const subscribe of [onPanelChanged, onSettingsChanged]) {
      void subscribe(read).then((stop) => {
        if (gone) stop();
        else stops.push(stop);
      });
    }
    return () => {
      gone = true;
      stops.forEach((stop) => stop());
    };
  }, [read]);
}

/**
 * A pair that falls short as one line: the button, or the theme, the two
 * tokens, the ratio with one decimal, as `contrastSaid` cuts it, and the one it needs:
 * `danger_key · color.button.text.rest on color.button.background.rest · 2.0:1 (needs 4.5:1)`.
 */
function ContrastLine({ failure }: { failure: ContrastFailure }) {
  const { check } = useTexts().settings;
  const number = useNumbers();
  const { component, foreground, background } = failure;
  const [ratio, needed] = [number(contrastSaid(failure.ratio), 1), number(failure.required)];
  return component === null
    ? check.theme(foreground, background, ratio, needed)
    : check.button(component, foreground, background, ratio, needed);
}

/** What is wrong with what the template says of a widget, as one line: `performance-meter: radar has no “sinal”`. */
function WidgetLine({ wrong }: { wrong: WidgetCheck }) {
  const { widget, widgets } = useTexts().settings.check;
  const number = useNumbers();
  const what = (): string => {
    if ("ratio" in wrong) return widgets.contrast(wrong.look, wrong.part, wrong.level, number(contrastSaid(wrong.ratio), 1), number(wrong.required));
    if ("part" in wrong) return widgets[wrong.kind](wrong.look, wrong.part);
    if ("look" in wrong) return widgets[wrong.kind](wrong.look);
    if ("at" in wrong) return widgets[wrong.kind](wrong.at);
    if ("setting" in wrong) return widgets[wrong.kind](wrong.setting);
    if ("button" in wrong) return widgets[wrong.kind](wrong.button);
    return widgets[wrong.kind];
  };
  return widget(wrong.widget, what());
}

/**
 * The pairs of a template's colours that fall short of their contrast under
 * `heading`, one line each, and after them what is wrong with its `widgets`, and how many things
 * more there are (`moreWidgets`); `none` when no
 * colour falls short, or nothing at all without it; and `children` after them. A warning: the
 * template is used as it is.
 */
export function ContrastProblems(props: {
  heading: string;
  failures: ContrastFailure[];
  widgets?: WidgetCheck[];
  moreWidgets?: number;
  none?: string;
  children?: ReactNode;
}) {
  const { check } = useTexts().settings;
  const { widgets = [], moreWidgets = 0 } = props;
  const isTold = props.failures.length === 0 && widgets.every(({ kind }) => kind !== "contrast");
  if (isTold && widgets.length === 0 && props.none === undefined) return null;
  return (
    <section className="import-view__notes" aria-label={props.heading}>
      <h2 className="import-view__heading">{props.heading}</h2>
      {isTold && props.none !== undefined && <p className="import-view__summary">{props.none}</p>}
      {props.failures.length + widgets.length > 0 && (
        <ul className="import-view__list">
          {props.failures.map((failure, index) => (
            <li className="import-view__note" key={index}>
              <ContrastLine failure={failure} />
            </li>
          ))}
          {widgets.map((wrong, index) => (
            <li className="import-view__note" key={`widget-${index}`}>
              <WidgetLine wrong={wrong} />
            </li>
          ))}
          {moreWidgets > 0 && <li className="import-view__note">{check.more(moreWidgets)}</li>}
        </ul>
      )}
      {props.children}
    </section>
  );
}

/** The languages a template says it is in, and a line for each one that lacks a text; nothing when it says none. */
function LanguagesOf({ languages }: { languages: LanguageCheck[] }) {
  const { check } = useTexts().settings;
  const nameOf = useLanguageNames();
  const lacking = languages.filter(({ missing }) => missing > 0);
  if (languages.length === 0) return null;
  return (
    <>
      <p className="import-view__summary">{check.languages(languages.map(({ tag }) => nameOf(tag)))}</p>
      {lacking.length > 0 && (
        <ul className="import-view__list">
          {lacking.map(({ tag, missing }) => (
            <li className="import-view__note" key={tag}>
              {check.missing(nameOf(tag), missing)}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** `\\.\DISPLAY6` as the settings name it: `DISPLAY6`. */
function displayName(id: string): string {
  return id.replace(/^\\\\\.\\/, "");
}

/**
 * The language Plinth and its templates speak: the system's, which says which one that is, or one
 * of those there are, each by its own name. With only one there is nothing to choose.
 */
function LanguageSetting({ onError }: { onError: (reason: Reason | null) => void }) {
  const { language } = useTexts().settings;
  const [settings, setSettings] = useState<LanguageSettings | null>(null);
  // Without an answer, the setting is not shown.
  useEffect(() => {
    languageSettings().then(setSettings, () => {});
  }, []);
  if (settings === null || settings.offered.length < 2) return null;
  const { chosen, system, offered } = settings;
  const name = offered.find(({ tag }) => tag === system)?.name ?? system;
  return (
    <label className="settings-window__setting settings-window__language">
      <span className="settings-window__label">{language.title}</span>
      <select
        className="settings-window__select"
        value={chosen ?? ""}
        onChange={(event) =>
          void setLanguage(event.target.value || null).then(
            (saved) => {
              setSettings(saved);
              onError(null);
            },
            (e: unknown) => onError(reasonOf(e)),
          )
        }
      >
        <option value="">{language.system(name)}</option>
        {offered.map(({ tag, name }) => (
          <option key={tag} value={tag} lang={tag}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

/** What the map and the lines under it say, from what is saved and the displays connected. */
function panelPlace(settings: DisplaySettings, displays: Display[], map: Texts["settings"]["map"]) {
  const main = mainDisplay(displays);
  const { monitor, placed } = settings;
  const found = displays.findIndex((display) => display.id === monitor);
  const missing = monitor !== null && found === -1 ? monitor : null;
  // The window on the main display is saved without one, whatever it is.
  const chosen = missing !== null ? null : monitor === null ? main : found;
  // With no display saved the panel is that window, even if `fullScreen` came with it.
  const fullScreen = monitor !== null && settings.fullScreen;
  const on = displays[placed.monitor === null ? main : displays.findIndex((d) => d.id === placed.monitor)];
  const whole = placed.fullScreen;
  const where =
    on === undefined
      ? whole
        ? map.fullScreenOnMain
        : map.windowOnMain
      : whole
        ? map.fullScreenOn(on.name)
        : map.windowOn(on.name);
  return {
    main,
    missing,
    chosen: chosen === -1 ? null : chosen,
    fullScreen,
    where,
    /** The chosen display, connected but with the panel elsewhere. */
    unfit:
      monitor !== null && missing === null && (placed.monitor !== monitor || placed.fullScreen !== fullScreen)
        ? displays[found].name
        : null,
  };
}

/**
 * One choice of a group: a radio whose label is the button drawn. `onPick` is
 * for another choice; `onKeep`, for the checked one picked again, with a click or with the space bar,
 * which clicks no radio that is already checked.
 */
function Option(props: {
  name: string;
  label: string;
  checked: boolean;
  disabled?: boolean;
  onPick: () => void;
  onKeep?: () => void;
}) {
  return (
    <label className="settings-window__option">
      <input
        type="radio"
        name={props.name}
        disabled={props.disabled}
        checked={props.checked}
        onChange={props.onPick}
        onClick={props.checked ? props.onKeep : undefined}
        onKeyDown={(event) => {
          if (event.key !== " " || !props.checked || props.onKeep === undefined) return;
          event.preventDefault();
          if (!event.repeat) props.onKeep();
        }}
      />
      {props.label}
    </label>
  );
}

/** A setting with its choices in one row, and the lines that explain it, by their ids. */
function Setting(props: {
  title: string;
  hints?: { id: string; text: ReactNode }[];
  children: ReactNode;
}) {
  const { hints = [] } = props;
  return (
    <fieldset
      className="settings-window__setting"
      aria-describedby={hints.length === 0 ? undefined : hints.map(({ id }) => id).join(" ")}
    >
      <legend className="settings-window__label">{props.title}</legend>
      {hints.length > 0 && (
        <div className="settings-window__hints">
          {hints.map(({ id, text }) => (
            <span id={id} key={id}>
              {text}
            </span>
          ))}
        </div>
      )}
      <div className="settings-window__options-row">{props.children}</div>
    </fieldset>
  );
}

/** A setting whose choices are too long for a row: a list, with the line that explains the one chosen, whose id is `id`. */
function ListSetting<Choice extends string>(props: {
  id: string;
  title: string;
  hint: string;
  value: Choice;
  choices: readonly Choice[];
  nameOf: (choice: Choice) => string;
  onChange: (choice: Choice) => void;
}) {
  const select = useId();
  return (
    <div className="settings-window__setting settings-window__listed">
      <label className="settings-window__label" htmlFor={select}>
        {props.title}
      </label>
      <select
        id={select}
        className="settings-window__select"
        aria-describedby={props.id}
        value={props.value}
        onChange={(event) => props.onChange(event.target.value as Choice)}
      >
        {props.choices.map((choice) => (
          <option key={choice} value={choice}>
            {props.nameOf(choice)}
          </option>
        ))}
      </select>
      <span className="settings-window__hints" id={props.id}>
        {props.hint}
      </span>
    </div>
  );
}

/** A setting that is on or off, with the line that explains it, whose id is `id`. */
function Switch(props: {
  id: string;
  title: string;
  hint: string;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <div className="settings-window__setting">
      <label className="settings-window__switch-label">
        <span className="settings-window__label">{props.title}</span>
        <input
          className="settings-window__switch"
          type="checkbox"
          aria-describedby={props.id}
          checked={props.checked}
          onChange={(event) => props.onChange(event.target.checked)}
        />
      </label>
      <span className="settings-window__hints" id={props.id}>
        {props.hint}
      </span>
    </div>
  );
}

/**
 * The settings of the panel: on the left where it goes, a map of the
 * displays, a line that says where it is now and the panel itself, small; on
 * the right the rest, with whether it is on this computer at all first. Every
 * change is sent at once, and what Rust answers is what is shown; a change it
 * refuses goes to `onError`, and the saved choice stays. Any choice picked
 * clears it, the checked one included, which sends nothing.
 *
 * `Window` on the main display is saved as no display at all, so it follows
 * the main display wherever Windows puts it. Picking another display keeps
 * `Full screen` or `Window`. A saved display that is not connected is kept and
 * shown under the map, checked but disabled, with the panel as a window
 * meanwhile: `Full screen` waits for it, `Window` gives it up, and a display
 * picked then gets the panel as a window. If the saved one is connected but
 * no template fits it, a line says so.
 *
 * `Key size` only counts with `Fixed keys`, and there the one checked is the
 * one the panel uses: those that do not fit are disabled, and picking the one
 * checked saves it in place of a larger one that waits for room. With
 * `Fill screen`, or with a template that sets its own keys, all are disabled
 * and the saved one is checked. A line says which it is.
 *
 * Everything is read again when the panel changes and when a press on it
 * changes a setting shown here. `Template check` lists the pairs of the active
 * template's colours that fall short of their contrast, or says there are
 * none; it only warns.
 */
export function SettingsView({ onError }: { onError: (reason: Reason | null) => void }) {
  const texts = useTexts().settings;
  const [displays, setDisplays] = useState<Display[] | null>(null);
  const [settings, setSettings] = useState<DisplaySettings | null>(null);
  const [checks, setChecks] = useState<TemplateCheck | null>(null);
  /** The last read asked for: an older answer that comes later is not shown. */
  const reading = useRef(0);
  /** The changes sent, and the last of them whose answer is shown. */
  const changes = useRef({ sent: 0, shown: 0 });
  const read = useCallback(() => {
    const turn = ++reading.current;
    const { shown } = changes.current;
    Promise.all([listDisplays(), displaySettings()]).then(
      ([list, saved]) => {
        if (turn !== reading.current) return;
        // A change was answered meanwhile: this may be from before it.
        if (shown !== changes.current.shown) return read();
        setDisplays(list);
        setSettings(saved);
      },
      (e: unknown) => onError(reasonOf(e)),
    );
    // Without an answer, the template check is not shown.
    templateChecks().then(setChecks, () => {});
  }, [onError]);
  useSettingsChanges(read);
  useEffect(read, [read]);

  /** Shows what Rust saved, unless a later change is shown already, or why it refused. */
  const answer = (request: Promise<DisplaySettings>) => {
    const turn = ++changes.current.sent;
    request.then(
      (saved) => {
        if (turn > changes.current.shown) {
          changes.current.shown = turn;
          setSettings(saved);
        }
        onError(null);
      },
      (e: unknown) => onError(reasonOf(e)),
    );
  };
  const dismiss = (event: MouseEvent) => {
    if (event.target instanceof HTMLInputElement) onError(null);
  };

  // The key size changes nothing now: the layout or the template sets the keys.
  const keysAreSet = settings !== null && (settings.layout === "fill" || settings.templateSetsKeys);
  const place = displays !== null && settings !== null ? panelPlace(settings, displays, texts.map) : null;
  const sendPlace = (index: number | null, fullScreen: boolean) => {
    if (displays === null || settings === null || place === null) return;
    const window = !fullScreen && (index === null || index === place.main);
    const monitor = window || index === null ? null : displays[index].id;
    answer(setDisplaySettings({ ...settings, monitor, fullScreen }));
  };

  return (
    <div className="settings-window__body" onClick={dismiss}>
      <div className="settings-window__map">
        {displays !== null && settings !== null && place !== null && (
          <>
            <DisplayMap
              displays={displays}
              chosen={place.chosen}
              fullScreen={place.missing === null && place.fullScreen}
              onPick={(index) => sendPlace(index, place.missing === null && place.fullScreen)}
            />
            {place.missing !== null && (
              <div className="settings-window__missing">
                <label>
                  <input type="radio" name="display" disabled checked readOnly />
                  {texts.map.notConnected(displayName(place.missing))}
                </label>
                <p>{texts.map.until}</p>
              </div>
            )}
            {place.unfit !== null && (
              <p className="settings-window__missing">{texts.map.unfit(place.unfit)}</p>
            )}
            <p className="settings-window__where">{place.where}</p>
            <PanelMiniature width={settings.panelWidth} height={settings.panelHeight} box={MINIATURE} />
          </>
        )}
      </div>
      <div className="settings-window__options">
        {displays !== null && settings !== null && place !== null && (
          <>
            <Switch
              id="on-screen-hint"
              title={texts.onScreen.title}
              hint={texts.onScreen.hint}
              checked={settings.onScreen}
              onChange={(on) => answer(setPanelOnScreen(on))}
            />
            <Setting title={texts.shownAs.title}>
              {WHOLE_DISPLAY.map((fullScreen) => (
                <Option
                  key={String(fullScreen)}
                  name="shown-as"
                  label={fullScreen ? texts.shownAs.fullScreen : texts.shownAs.window}
                  disabled={fullScreen && (place.chosen === null || displays[place.chosen].id === null)}
                  checked={place.fullScreen === fullScreen}
                  onPick={() => sendPlace(place.chosen, fullScreen)}
                  // Kept, the window stops depending on a display: on a missing one it is given up for
                  // the main one, and on the main one it follows whichever that is.
                  onKeep={
                    !fullScreen && settings.monitor !== null && (place.missing !== null || place.chosen === place.main)
                      ? () => sendPlace(null, false)
                      : undefined
                  }
                />
              ))}
            </Setting>
            <Setting title={texts.sidebarSide.title}>
              {SIDEBAR_SIDES.map((side) => (
                <Option
                  key={side}
                  name="sidebar-side"
                  label={texts.sidebarSide[side]}
                  checked={settings.sidebarSide === side}
                  onPick={() => answer(setSidebarSide(side))}
                />
              ))}
            </Setting>
            <Switch
              id="mouse-hint"
              title={texts.mouse.title}
              hint={texts.mouse.hint}
              checked={settings.keepMouseOff}
              onChange={(on) => answer(setKeepMouseOff(on))}
            />
            <Switch
              id="windows-hint"
              title={texts.windows.title}
              hint={texts.windows.hint}
              checked={settings.keepWindowsOff}
              onChange={(on) => answer(setKeepWindowsOff(on))}
            />
            <Setting title={texts.layout.title}>
              {LAYOUTS.map((layout) => (
                <Option
                  key={layout}
                  name="layout"
                  label={texts.layout[layout]}
                  checked={settings.layout === layout}
                  onPick={() => answer(setLayout(layout))}
                />
              ))}
            </Setting>
            <Setting
              title={texts.keySize.title}
              hints={[
                { id: "key-size-hint", text: keySizeLine(settings, texts.keySize) },
                { id: "fit-hint", text: texts.keySize.fits(settings.fitRows, settings.fitCols) },
              ]}
            >
              {KEY_SIZES.map((size) => (
                <Option
                  key={size}
                  name="key-size"
                  label={texts.keySize[size]}
                  disabled={keysAreSet || !settings.keysThatFit.includes(size)}
                  checked={size === (keysAreSet ? settings.keySize : settings.keyInUse)}
                  onPick={() => answer(setKeySize(size))}
                  onKeep={size === settings.keySize ? undefined : () => answer(setKeySize(size))}
                />
              ))}
            </Setting>
            <ListSetting
              id="motion-hint"
              title={texts.motion.title}
              hint={motionLine(settings.motion, texts.motion)}
              value={settings.motion}
              choices={MOTIONS}
              nameOf={(motion) => texts.motion[motion]}
              onChange={(motion) => answer(setMotion(motion))}
            />
            <ListSetting
              id="moving-pictures-hint"
              title={texts.movingPictures.title}
              hint={movingPicturesLine(settings.movingPictures, texts.movingPictures)}
              value={settings.movingPictures}
              choices={MOVING_PICTURES}
              nameOf={(moving) => texts.movingPictures[moving]}
              onChange={(moving) => answer(setMovingPictures(moving))}
            />
            <LanguageSetting onError={onError} />
          </>
        )}
        {checks !== null && (
          <ContrastProblems heading={texts.check.title} failures={checks.contrast} widgets={checks.widgets} moreWidgets={checks.moreWidgets} none={texts.check.none}>
            <LanguagesOf languages={checks.languages} />
          </ContrastProblems>
        )}
      </div>
    </div>
  );
}
