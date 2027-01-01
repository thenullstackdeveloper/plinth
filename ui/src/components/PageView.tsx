import { AnimatePresence, motion, useIsPresent, useReducedMotion } from "motion/react";
import {
  type ComponentProps,
  type CSSProperties,
  type PointerEvent,
  type ReactNode,
  type Ref,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import type {
  ComponentDto,
  GestureKind,
  KeyGrid,
  MotionMode,
  NavTransition,
  PageDto,
  TemplateImages,
  ViewKey,
  WidgetDto,
} from "../adapters/panelApi";
import { createDragGuard } from "../dragGuard";
import { createGesture } from "../gesture";
import { copyPainted, paintedImages, safeImageSrc } from "../image";
import {
  animationKey,
  isReduced,
  type PageTransitionKind,
  pageTransition,
  snapBack,
  variantsFor,
  viewChange,
} from "../motion";
import { usePanelStore } from "../store/panelStore";
import { type Texts, useTexts } from "../texts";
import { handleSwipeEnd } from "../swipe";
import { themeStyle } from "../theme";
import { useWidgetSaid, WidgetCell } from "./WidgetCell";

/** `n` grid tracks of `size` pixels each: the square keys. */
function tracks(n: number, size: number): string {
  return `repeat(${n}, ${size}px)`;
}

/** `n` grid tracks that share the page area, none smaller than `min` pixels. */
function stretchedTracks(n: number, min: number): string {
  return `repeat(${n}, minmax(${min}px, 1fr))`;
}

/**
 * The page's grid. With `fill`, the page's own rows and columns stretch over
 * the whole page area, each at least the grid's `keySize`. With `fixed`, as many
 * square keys as fit (the page's rows and columns at least), centred, with
 * the key's side for the icon in it.
 */
function surfaceStyleOf(grid: KeyGrid, rows: number, cols: number): CSSProperties {
  if (grid.mode === "fill") {
    return {
      gridTemplateRows: stretchedTracks(rows, grid.keySize),
      gridTemplateColumns: stretchedTracks(cols, grid.keySize),
    };
  }
  return {
    gridTemplateRows: tracks(Math.max(grid.rows, rows), grid.keySize),
    gridTemplateColumns: tracks(Math.max(grid.cols, cols), grid.keySize),
    justifyContent: "center",
    alignContent: "center",
    "--rt-key-size": `${grid.keySize}px`,
  } as CSSProperties;
}

/**
 * The cells of a `rows` × `cols` grid that no button covers, as the grid
 * lines of an empty slot, in reading order.
 */
function emptyCells(components: ComponentDto[], rows: number, cols: number): { row: number; col: number }[] {
  const covered = new Set<string>();
  for (const c of components) {
    for (let row = c.row; row < c.row + (c.rowSpan ?? 1); row++) {
      for (let col = c.col; col < c.col + (c.colSpan ?? 1); col++) covered.add(`${row},${col}`);
    }
  }
  const cells: { row: number; col: number }[] = [];
  for (let row = 0; row < rows; row++) {
    for (let col = 0; col < cols; col++) {
      if (!covered.has(`${row},${col}`)) cells.push({ row, col });
    }
  }
  return cells;
}

/** The grid lines a button covers: from one more than its `row` and `col`, over its spans (1 when absent). */
function cellsOf(component: ComponentDto): CSSProperties {
  return {
    gridRow: `${component.row + 1} / span ${component.rowSpan ?? 1}`,
    gridColumn: `${component.col + 1} / span ${component.colSpan ?? 1}`,
  };
}

/** The URI of image `id`, only if the table has it: the store kept only the URIs `safeImageSrc` lets through. */
function imageOf(images: TemplateImages, id: string | undefined): string | null {
  return id !== undefined && Object.hasOwn(images, id) ? images[id] : null;
}

/**
 * The store's images as a key paints them: with motion reduced, as
 * `PageView` reads it from the user's `motion` in the view and the system,
 * or with `performance` as how much the pictures move, each animated image
 * standing still; and with `balanced`, slowed if it can be. The panel's
 * background takes them the same way.
 */
export function useKeyImages(): TemplateImages {
  const images = usePanelStore((s) => s.images);
  const motion = usePanelStore((s) => s.view?.motion ?? "system");
  const moving = usePanelStore((s) => s.view?.movingPictures ?? "quality");
  // The system's `null` before its preference is known: as if not reduced.
  return paintedImages(images, isReduced(motion, useReducedMotion() ?? false), moving);
}

/**
 * The `background-image` of a page, or of the whole panel, built only from a
 * URI that passes `safeImageSrc`, never from the template's text; nothing
 * without one.
 */
export function backgroundOf(uri: string | null): CSSProperties {
  const safe = safeImageSrc(uri);
  return safe === null ? {} : { backgroundImage: `url("${safe}")` };
}

/**
 * The icon of `component` at `uri`: an `<img>` for an icon from a file, or,
 * for one Plinth brings by name (`iconMask`), a `<span>` of the same class
 * and size, the icon's box, holding the glyph: a `<span>` that fills the box
 * and paints `color.button.icon.rest` (or `.toggled`) through the icon as a
 * CSS mask. Rust gives the icon the text's colour wherever a layer changes
 * the text and not the icon. The box carries the shadow, which the mask
 * would cut off the glyph. The mask is built only from a URI that passes
 * `safeImageSrc`; nothing without one.
 *
 * Right before the icon, its chip: an empty `<span>` that panel.css draws as
 * a circle of `color.button.chip.background.rest` (or `.toggled`) behind the
 * icon, transparent unless a layer gives it a colour. Only with an icon, and
 * before it so the icon is painted over it in the order of the page.
 */
function ButtonIcon(props: { component: ComponentDto; uri: string; onError?: () => void }) {
  const chip = <span className="plinth-button__chip" aria-hidden="true" />;
  if (props.component.iconMask !== true) {
    return (
      <>
        {chip}
        <img className="plinth-button__icon" src={props.uri} alt="" draggable={false} onError={props.onError} />
      </>
    );
  }
  const safe = safeImageSrc(props.uri);
  if (safe === null) return null;
  return (
    <>
      {chip}
      <span className="plinth-button__icon" aria-hidden="true">
        <span className="plinth-button__icon--mask" style={{ maskImage: `url("${safe}")` }} />
      </span>
    </>
  );
}

/**
 * What `component` says: its label and, under it, its sublabel, smaller, together in
 * `.plinth-button__text`, which takes the place of the label in the button's layout. The
 * sublabel is never the button's name: it is `aria-hidden`, and the button gives it as its
 * `aria-description`. With `hideLabel` neither is seen: the label is kept out of sight as the
 * button's name, and the sublabel is not drawn. Each is read in its own direction: from right to
 * left if its first letters are.
 */
function ButtonText(props: { component: ComponentDto; label: string }) {
  if (props.component.hideLabel === true) return <span className="plinth-visually-hidden" dir="auto">{props.label}</span>;
  const { sublabel } = props.component;
  return (
    <span className="plinth-button__text">
      <span className="plinth-button__label" dir="auto">{props.label}</span>
      {sublabel !== undefined && (
        <span className="plinth-button__sublabel" dir="auto" aria-hidden="true">
          {sublabel}
        </span>
      )}
    </span>
  );
}

/** How a drawing moves for each copy of the pictures that is painted: what slows or stops them does the same to it. */
const MOTION_OF = { still: "still", balanced: "steps" } as const;

/** What the widget of `component` shows, in place of an icon and a text: its drawing, its value and the name of the button. */
function ButtonWidget(props: { component: ComponentDto; widget: WidgetDto; label: string; hasImage: boolean; language?: string | null }) {
  const { component, widget } = props;
  const looks = usePanelStore((s) => s.looks);
  const motion = usePanelStore((s) => s.view?.motion ?? "system");
  const moving = usePanelStore((s) => s.view?.movingPictures ?? "quality");
  const copy = copyPainted(isReduced(motion, useReducedMotion() ?? false), moving);
  return (
    <WidgetCell
      widget={widget}
      look={Object.hasOwn(looks, widget.look) ? looks[widget.look] : ""}
      label={props.label}
      hideLabel={component.hideLabel === true}
      hasImage={props.hasImage}
      motion={copy === null ? "full" : MOTION_OF[copy]}
      language={props.language}
    />
  );
}

/** How long the flash of a long press that fired lasts, in milliseconds. */
const FLASH_MS = 150;

/**
 * The shortest beat of a loop's `pulse`, in milliseconds: at most two flashes
 * a second, under the three a second of WCAG 2.3.1.
 */
const MIN_PULSE_MS = 500;

/** How long one beat of a loop's `pulse` lasts: its `everyMs`, never under {@link MIN_PULSE_MS}. */
function loopPeriod(everyMs: number): string {
  return `${Math.max(everyMs, MIN_PULSE_MS)}ms`;
}

/**
 * Whether the point of `event` falls on the element it was sent to, its edges
 * included. A finger's moves and lift reach the element it went down on even
 * after moving off it, so only the point tells.
 */
export function over(event: PointerEvent<HTMLElement>): boolean {
  const r = event.currentTarget.getBoundingClientRect();
  return event.clientX >= r.left && event.clientX <= r.right && event.clientY >= r.top && event.clientY <= r.bottom;
}

/**
 * A panel button, on a page or in the sidebar, and what it shows: an image
 * filling its face (only where `allowImage`, on the panel) or an icon next to
 * its label, and the label, seen or hidden, with its sublabel under it
 * (`ButtonText`). The images are decorative, so `label` is always the
 * button's name, even when it is hidden from view, and the sublabel its
 * description.
 * A button Rust says is not `enabled` is `aria-disabled` and dimmed, never
 * `disabled`: it still presses, and Rust decides what the press does.
 * A Quit is never blank: with its name hidden and no image or icon that can
 * be drawn, its name is seen. Nor is a button with a widget, whose name says
 * its value and its level too.
 *
 * It taps when the pointer that went down on it goes up inside it, a
 * finger by where it lifts, a mouse or a pen by lifting over the button, as
 * leaving it cancels. Without a long press that is however long it was
 * held. With one (`component.longPress`), holding it the template's
 * `longPressMs` fires the long press at once, and lifting after fires
 * nothing more; a pointer that left the button, or that `ignore()` says a
 * drag took, never fires it. With a double tap (`component.doubleTap`), a
 * tap waits the template's `doubleTapMs`: a second one in that time fires
 * the double tap instead, and none sends the tap then; a button without
 * one never waits. Other fingers on it meanwhile are ignored; a
 * cancelled pointer never presses. Enter and Space tap at once, through
 * the click they fire, even with a double tap; a pointer's click does not,
 * as its lift already pressed.
 *
 * While the long press is coming the button has `data-holding`, and for a
 * moment after it fired `data-fired`: panel.css draws them on its layer,
 * only when Rust says the long press is `enabled`.
 *
 * A button that repeats (`component.repeats`) presses with `"down"` as the
 * pointer goes down on it, and asks the store to release it as that pointer
 * lifts, leaves it or is cancelled, once; its lift is never a tap. Enter and
 * Space still tap it, which sends its keys once.
 *
 * While Rust says the button keeps something running (`component.active`),
 * it has `data-active` with its kind, `hold` for a key held down or `loop`
 * for a loop or a repeat, which look the same, and `data-active-effect`
 * with how the template's `effects` draw it (`effects.hold` for a hold,
 * `effects.loop` for a loop or a repeat): panel.css gives `glow` its border
 * and makes `pulse` beat. A beat lasts `--rt-loop-period`, its
 * `everyMs` but never under `MIN_PULSE_MS`, so it never flashes more than
 * twice a second.
 *
 * A button with no tap (`actionKind: "none"`) only shows: it is drawn the
 * same, but is not a `button` (see `PanelReadout`). One with a widget may
 * still have a long press or a double tap: then it is a button whose tap does
 * nothing, dimmed only when none of the two would do what it says.
 */
export function PanelButton(props: PanelButtonProps) {
  return props.component.actionKind === "none" && !hasGestureAlone(props.component) ? (
    <PanelReadout
      component={props.component}
      label={props.label}
      language={props.language}
      allowImage={props.allowImage}
      style={props.style}
    />
  ) : (
    <PressableButton {...props} />
  );
}

/** Whether `component` has a long press or a double tap and no tap, which only a button with a widget may. */
function hasGestureAlone({ actionKind, widget, longPress, doubleTap }: ComponentDto): boolean {
  return actionKind === "none" && widget !== undefined && (longPress !== undefined || doubleTap !== undefined);
}

/**
 * Whether `component` shows pressed: the lock while the panel is `locked`, and a mouse button while
 * `mouseGuard` keeps the mouse off it; `undefined`, never pressed, for any other button.
 */
export function toggledBy(component: ComponentDto, on: { locked: boolean; mouseGuard: boolean }): boolean | undefined {
  if (component.appAction === "toggle_lock") return on.locked;
  return component.appAction === "toggle_mouse_guard" ? on.mouseGuard : undefined;
}

/**
 * What `component` is called: its label or, without one, its id. The one that quits always has a word, that of
 * its question in the language of the window: with `isOurs`, it is not in the language of the template.
 */
export function nameOf(component: ComponentDto, say: Texts["panel"]): { label: string; isOurs: boolean } {
  const { label } = component;
  if (component.appAction === "quit" && (label ?? "").trim() === "") return { label: say.quit.confirm, isOurs: true };
  return { label: label ?? component.id, isOurs: false };
}

/** What a `PanelButton` is drawn from. */
export interface PanelButtonProps {
  /** The button as Rust sends it: its action, place, image and icon, style, gestures, and whether it is `enabled` or `active`. */
  component: ComponentDto;
  /** The button's name, shown unless the component hides it. */
  label: string;
  /** The language the button says that in, if it is not the one of the window and somebody says it. */
  language?: string | null;
  /** Whether the button may show its image, as those of the panel; those of a dialog have none. */
  allowImage: boolean;
  /** Whether it shows pressed, as `aria-pressed`; absent for a button that never toggles. */
  pressed?: boolean;
  /** Inline style from the page or the sidebar: the button's own colours and, on a page, its cells in the grid. */
  style?: CSSProperties;
  /** A press: whether a finger made it, and the gesture, none for a tap. */
  onPress: (touch: boolean, gesture?: GestureKind) => void;
  /** Whether a drag took the pointer, so no long press fires: never when absent, as in the sidebar. */
  ignore?: () => boolean;
}

/**
 * A button with no tap (`actionKind: "none"`), which only shows a value Rust
 * reads: drawn as a `PanelButton`, with its image, its icon and its label, but
 * not a `button`. It is never pressed and never dimmed, whatever `enabled`
 * says, and a screen reader reads it as an image named by its label, as it
 * reads `SidebarIndicator`, with its sublabel as its description. The pointer
 * goes through it to the page, so it shows no press feedback and a swipe that
 * starts on it still moves the page. With a widget it is a `meter`, which goes
 * from 0 to 100 and says its value with its unit and its level; or, with no
 * reading, an image whose name says so.
 */
function PanelReadout(props: Omit<PanelButtonProps, "onPress" | "pressed" | "ignore">) {
  const images = useKeyImages();
  const { component } = props;
  const { widget } = component;
  const said = useWidgetSaid(widget, props.language);
  const fill = widget?.value == null ? undefined : widget.numbers.fill;
  const image = props.allowImage ? imageOf(images, component.imageId) : null;
  const icon = imageOf(images, component.iconId);
  const className = [
    "plinth-button",
    widget !== undefined && "plinth-button--widget",
    image !== null && "plinth-button--image",
    icon !== null && "plinth-button--icon",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <div
      className={className}
      lang={props.language ?? undefined}
      {...(said !== null && fill !== undefined
        ? { role: "meter", "aria-label": props.label, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": fill, "aria-valuetext": said }
        : { role: "img", "aria-label": said === null ? props.label : `${props.label}, ${said}` })}
      aria-description={component.sublabel}
      data-readout=""
      style={{ ...props.style, pointerEvents: "none" }}
    >
      {image !== null && <img className="plinth-button__image" src={image} alt="" draggable={false} />}
      {icon !== null && <ButtonIcon component={component} uri={icon} />}
      {widget === undefined ? (
        <ButtonText component={component} label={props.label} />
      ) : (
        <ButtonWidget component={component} widget={widget} label={props.label} hasImage={image !== null} language={props.language} />
      )}
    </div>
  );
}

/** A `PanelButton` with a tap: a real `button`, as described there. */
function PressableButton(props: PanelButtonProps) {
  const images = useKeyImages();
  const longPressMs = usePanelStore((s) => s.view?.gestures.longPressMs ?? null);
  const holdEffect = usePanelStore((s) => s.view?.effects.hold ?? "glow");
  const loopEffect = usePanelStore((s) => s.view?.effects.loop ?? "pulse");
  const doubleTapMs = usePanelStore((s) => s.view?.gestures.doubleTapMs ?? null);
  const releasePress = usePanelStore((s) => s.releasePress);
  const { component } = props;
  const [holding, setHolding] = useState(false);
  const [fired, setFired] = useState(false);
  // The times of the gestures the button has: `null` for one it lacks, which never waits.
  const times = () => ({
    longPressMs: component.longPress === undefined ? null : longPressMs,
    doubleTapMs: component.doubleTap === undefined ? null : doubleTapMs,
  });
  // What the gesture reads when it happens: the props and times of the last render.
  const live = useRef({ props, releasePress, ...times() });
  useLayoutEffect(() => {
    live.current = { props, releasePress, ...times() };
  });
  // Whether the pointer that went down was a finger.
  const touch = useRef(false);
  const flash = useRef<number | undefined>(undefined);
  const element = useRef<HTMLButtonElement>(null);
  useEffect(() => () => window.clearTimeout(flash.current), []);
  const [gesture] = useState(() =>
    createGesture(
      {
        get longPressMs() {
          return live.current.longPressMs;
        },
        get doubleTapMs() {
          return live.current.doubleTapMs;
        },
        get repeat() {
          return live.current.props.component.repeats === true;
        },
        ignore: () => live.current.props.ignore?.() ?? false,
      },
      {
        onTap: () => {
          if (!hasGestureAlone(live.current.props.component)) live.current.props.onPress(touch.current);
        },
        onLongPress: () => {
          // The flash goes on the button now, before the press goes out, not
          // a render later: so it shows when the key does. The state keeps
          // React in step and takes it off after the flash.
          const button = element.current;
          if (button !== null && live.current.props.component.longPress?.enabled === true) {
            button.removeAttribute("data-holding");
            button.setAttribute("data-fired", "");
          }
          setHolding(false);
          setFired(true);
          window.clearTimeout(flash.current);
          flash.current = window.setTimeout(() => setFired(false), FLASH_MS);
          live.current.props.onPress(touch.current, "longPress");
        },
        onDoubleTap: () => live.current.props.onPress(touch.current, "doubleTap"),
        onLongPressStart: () => setHolding(true),
        onLongPressEnd: () => setHolding(false),
        onRepeatStart: () => live.current.props.onPress(touch.current, "down"),
        onRepeatEnd: () => void live.current.releasePress(live.current.props.component.id),
      },
    ),
  );
  /** The pictures of a Quit the browser could not draw, by their URIs. */
  const [broken, setBroken] = useState<ReadonlySet<string>>(new Set());
  const isQuit = component.appAction === "quit";
  const drawn = (uri: string | null) => (uri !== null && isQuit && broken.has(uri) ? null : uri);
  const onBroken = (uri: string) => (isQuit ? () => setBroken((all) => new Set(all).add(uri)) : undefined);
  const image = props.allowImage ? drawn(imageOf(images, component.imageId)) : null;
  // With an image as well, the icon is drawn over it.
  const icon = drawn(imageOf(images, component.iconId));
  const isBlank = isQuit && component.hideLabel === true && image === null && icon === null;
  // The long press is drawn only while it would do what it says.
  const drawLongPress = component.longPress?.enabled === true;
  const { active, widget } = component;
  const said = useWidgetSaid(widget, props.language);
  const isTapless = hasGestureAlone(component);
  const isEnabled = isTapless ? drawLongPress || component.doubleTap?.enabled === true : component.enabled;
  // A repeat is drawn as a loop: both beat with their `everyMs`.
  const activeKind = active?.kind === "repeat" ? "loop" : active?.kind;
  const activeEffect = active === undefined ? undefined : activeKind === "loop" ? loopEffect : holdEffect;
  const style =
    active !== undefined && active.kind !== "hold"
      ? ({ ...props.style, "--rt-loop-period": loopPeriod(active.everyMs) } as CSSProperties)
      : props.style;
  const className = [
    "plinth-button",
    widget !== undefined && "plinth-button--widget",
    image !== null && "plinth-button--image",
    icon !== null && "plinth-button--icon",
    drawLongPress && "plinth-button--long-press",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <button
      ref={element}
      type="button"
      className={className}
      lang={props.language ?? undefined}
      data-app-action={component.appAction ?? undefined}
      data-holding={drawLongPress && holding ? "" : undefined}
      data-fired={drawLongPress && fired ? "" : undefined}
      data-active={activeKind}
      data-active-effect={activeEffect}
      aria-label={said === null ? undefined : `${props.label}, ${said}`}
      aria-pressed={props.pressed}
      aria-disabled={isEnabled ? undefined : true}
      aria-description={component.sublabel}
      style={style}
      onPointerDown={(e) => {
        // Only the main button presses: never a right click.
        if (e.button !== 0) return;
        touch.current = e.pointerType === "touch";
        gesture.down(e.pointerId);
      }}
      onPointerMove={(e) => {
        if (!over(e)) gesture.left(e.pointerId);
      }}
      onPointerUp={(e) => gesture.up(e.pointerId, e.pointerType !== "touch" || over(e))}
      onPointerCancel={(e) => gesture.cancel(e.pointerId)}
      onPointerLeave={(e) => {
        if (e.pointerType !== "touch") gesture.cancel(e.pointerId);
      }}
      onClick={(e) => {
        if (e.detail === 0 && !isTapless) props.onPress(false);
      }}
    >
      {image !== null && <img className="plinth-button__image" src={image} alt="" draggable={false} onError={onBroken(image)} />}
      {drawLongPress && <span className="plinth-button__long-press" aria-hidden="true" />}
      {icon !== null && <ButtonIcon component={component} uri={icon} onError={onBroken(icon)} />}
      {widget === undefined ? (
        <ButtonText component={isBlank ? { ...component, hideLabel: false } : component} label={props.label} />
      ) : (
        <ButtonWidget component={component} widget={widget} label={props.label} hasImage={image !== null} language={props.language} />
      )}
    </button>
  );
}

/** The states of every page: what each change does comes in its `custom`, a `ViewChange`. */
const variants = variantsFor();

/**
 * The outer, animated layer of a page. While `AnimatePresence` takes a page
 * out it stays on screen but is inert: no click, no focus, out of the
 * accessibility tree. The `ref` reaches the element, which `popLayout` measures.
 */
function PageSlide(props: ComponentProps<typeof motion.div> & { ref?: Ref<HTMLDivElement> }) {
  const present = useIsPresent();
  return <motion.div {...props} inert={!present} />;
}

/**
 * The page of the view on screen. The outer element animates the change of
 * view with a transform string, and carries the page's background, so it
 * slides with the page; the inner one is the draggable surface, because
 * Motion's drag moves `x` and a transform string on the same element would
 * cancel it.
 *
 * What moves, and how, is Rust's to say: the page animates by
 * `animationKey(generation, viewKey)`, and moves as `viewChange` reads
 * `change` under the template's `transition` and the user's `motion`, which
 * asks the system's "reduce motion" only with `system`: a change of page
 * slides, a change of folder zooms. A new
 * template is a new `generation`, which mounts a new `AnimatePresence`: its
 * page comes in place, with nothing leaving. The change of page is the
 * template's `transition`: `slide` and `fade` run in `AnimatePresence`, the
 * leaving page and the new one together; `none` goes without it, so a new
 * `key` replaces the old page in the same render, with no frame of the
 * leaving one.
 */
export function PageView(props: {
  /** The page to draw: its components, the size of its grid and its background. */
  page: PageDto;
  /** The key of the view the page is of, sent back with every press on it. */
  viewKey: ViewKey;
  /** How many templates the panel has loaded: a new one is never a change of page. */
  generation: number;
  /** How this view came from the one before, as Rust decides it. */
  change: NavTransition;
  /**
   * The square keys that fit the page area and the layout: with `fixed`, the
   * grid has those keys, at least the page's rows and columns; with `fill`,
   * the page's rows and columns, each at least the key's side.
   */
  grid: KeyGrid;
  /** Whether the page can be swiped now, as Rust's `canSwipe` says: it drags only then. */
  canSwipe: boolean;
  /** How long the change of page takes, in milliseconds. */
  transitionMs: number;
  /** How the page changes, from the template's effects; `slide` when absent. */
  transition?: PageTransitionKind;
  /** How the panel moves, as the user chose it and Rust sends it. */
  motion: MotionMode;
  /** Whether the panel is locked: a button that locks it shows pressed. */
  locked: boolean;
  /** Whether the mouse is kept off the panel, as Rust's `mouseGuard` says. */
  mouseGuard: boolean;
  /** The language of the template's texts, as Rust's `language` says; none when nothing says it. */
  language?: string | null;
  /** What floats over the page and stays still when it changes, such as the error strip. */
  children?: ReactNode;
}) {
  const { panel: texts } = useTexts();
  const pressButton = usePanelStore((s) => s.pressButton);
  const navigate = usePanelStore((s) => s.navigate);
  const sectionRef = useRef<HTMLElement>(null);
  const guard = useRef(createDragGuard()).current;
  const { components, rows, cols, backgroundId } = props.page;
  const kind = props.transition ?? "slide";
  // The system's `null` before its preference is known: as if not reduced.
  const reduced = isReduced(props.motion, useReducedMotion() ?? false);
  // A background moves as the images of the keys do.
  const moving = usePanelStore((s) => s.view?.movingPictures ?? "quality");
  const images = paintedImages(usePanelStore((s) => s.images), reduced, moving);
  const move = viewChange(props.change, kind, reduced);
  // Only fixed keys show the cells without a button, on all the keys.
  const slots =
    props.grid.mode === "fixed"
      ? emptyCells(components, Math.max(props.grid.rows, rows), Math.max(props.grid.cols, cols))
      : [];

  const slide = (
    <PageSlide
      key={animationKey(props.generation, props.viewKey)}
      className="page-slide"
      custom={move}
      variants={variants}
      // Without `AnimatePresence`, the new page starts where it stays.
      initial={kind === "none" ? false : "enter"}
      animate="center"
      exit="exit"
      transition={pageTransition(props.transitionMs)}
      style={backgroundOf(imageOf(images, backgroundId))}
    >
      <motion.div
        className="page-surface"
        data-mode={props.grid.mode}
        style={surfaceStyleOf(props.grid, rows, cols)}
        drag={props.canSwipe ? "x" : false}
        dragConstraints={{ left: 0, right: 0 }}
        dragElastic={0.2}
        // No momentum past where the finger let go, and a firm spring back.
        dragMomentum={false}
        dragTransition={snapBack}
        onDragStart={() => guard.dragStarted()}
        onDragEnd={(_, info) => {
          guard.dragEnded();
          handleSwipeEnd(info, sectionRef.current?.getBoundingClientRect().width ?? 0, props.canSwipe, (intent) => void navigate(intent));
        }}
      >
        {slots.map(({ row, col }) => (
          <div
            key={`slot-${row}-${col}`}
            className="plinth-slot"
            aria-hidden="true"
            style={{ gridRow: `${row + 1} / span 1`, gridColumn: `${col + 1} / span 1` }}
          />
        ))}
        {components.map((component) => {
          const name = nameOf(component, texts);
          return (
            <PanelButton
              key={component.id}
              component={component}
              label={name.label}
              language={name.isOurs ? null : props.language}
              allowImage
              pressed={toggledBy(component, props)}
              // Its own colours, if its `style` gives any, over the theme
              // the panel sets: only on the button, so its neighbours keep it.
              style={{ ...themeStyle(component.style ?? {}), ...cellsOf(component) }}
              ignore={() => guard.shouldIgnorePress()}
              // The button asks `ignore` when a pointer lifts and when a long
              // press would fire, so the lift that ends a drag presses nothing.
              // A tap a double tap held back is not asked again when it goes
              // out: a drag started meanwhile is another pointer's.
              onPress={(touch, gesture) => {
                // The key of the view this page was drawn for, not of the one on screen now.
                void pressButton(component, props.viewKey, touch, gesture);
              }}
            />
          );
        })}
      </motion.div>
    </PageSlide>
  );

  return (
    <section className="page" aria-label={texts.page} ref={sectionRef}>
      {kind === "none" ? (
        slide
      ) : (
        // `popLayout`: the leaving and the entering page change at the same
        // time, so the whole change lasts `transitionMs`, not twice that.
        <AnimatePresence key={props.generation} mode="popLayout" custom={move} initial={false}>
          {slide}
        </AnimatePresence>
      )}
      {props.children}
    </section>
  );
}
