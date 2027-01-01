import { type CSSProperties, useLayoutEffect, useMemo, useRef } from "react";

import type { WidgetDto } from "../adapters/panelApi";
import { useLanguage, useTexts } from "../texts";

/** What a `WidgetCell` is drawn from. */
export interface WidgetCellProps {
  /** What the widget says now, as Rust sends it. */
  widget: WidgetDto;
  /** Its drawing, an SVG; empty when there is none of that name. */
  look: string;
  /** The button's name. */
  label: string;
  /** Whether the name is kept out of sight. */
  hideLabel: boolean;
  /** Whether the button has a picture under it, and so is never blank. */
  hasImage?: boolean;
  /** How the drawing moves: as it is drawn, in steps, or not at all. */
  motion: "full" | "steps" | "still";
  /** The language the button says its value in, if it is not the one of the window and somebody says it. */
  language?: string | null;
}

/** What a button shows that has no value. */
const NO_VALUE = "\u2013";

/** Writes the value of a widget with its unit, as `language` does, or the window's without one: `46%`, `46 %`. A dash without a value. */
export function useWidgetValue(value: WidgetDto["value"], language?: string | null): string {
  const own = useLanguage();
  if (value === null) return NO_VALUE;
  // Rust has written the number, so only what goes around it is taken: here there is one that is always the same.
  const unit = value.unit === "percent" ? ({ style: "percent" } as const) : ({ style: "unit", unit: "gigabyte" } as const);
  const parts = new Intl.NumberFormat(language ?? own, unit).formatToParts(0);
  return parts.map((part) => (part.type === "integer" ? value.text : part.value)).join("");
}

/**
 * What a screen reader says of `widget`, or `null` without one: its value with its unit and, in the warning and in the
 * alarm, that it is there; or that there is no reading.
 */
export function useWidgetSaid(widget: WidgetDto | undefined, language?: string | null): string | null {
  const { panel: say } = useTexts();
  const value = useWidgetValue(widget?.value ?? null, language);
  if (widget === undefined) return null;
  if (widget.value === null) return say.noValue;
  return widget.level === "ok" ? value : `${value}, ${say.levelSaid(widget.level)}`;
}

/** The `<svg>` of `look`, or `null` if it is not one. */
function drawingOf(look: string): Element | null {
  if (look === "") return null;
  const read = new DOMParser().parseFromString(look, "image/svg+xml");
  return read.querySelector("parsererror") === null && read.documentElement.localName === "svg" ? read.documentElement : null;
}

/** How many letters the longest word of `name` has. */
const longestWord = (name: string) => Math.max(1, ...name.split(/\s+/).map((word) => [...word].length));

/** In how many steps the drawing of `parts` goes round when it goes in steps: ten each second. */
function stepsOf(parts: WidgetDto["parts"]): { "--w-steps"?: number } {
  const ms = parseFloat(parts.turn ?? "");
  return Number.isNaN(ms) ? {} : { "--w-steps": Math.max(1, Math.round(ms / 100)) };
}

/** What `widget` tells its drawing, as the attributes and the properties of the element that holds it. */
function toldTo({ level, numbers, parts }: WidgetDto, motion: WidgetCellProps["motion"]) {
  const named = <T,>(prefix: string, all: Record<string, T>) =>
    Object.fromEntries(Object.entries(all).map(([name, value]) => [`${prefix}${name}`, value]));
  return {
    ...named("data-", numbers),
    "data-level": level,
    "data-motion": motion,
    style: { ...named("--n-", numbers), ...named("--w-", parts), ...stepsOf(parts) } as CSSProperties,
  };
}

/**
 * The drawing of a widget, in a shadow root of its own: its styles reach nothing of the panel. What it says of its own
 * host goes no further than the box it is in, which takes no touch and nothing leaves. It is put there once: a reading
 * only changes what its host is told, so what turns goes on.
 */
function Drawing(props: { drawing: Element; widget: WidgetDto; motion: WidgetCellProps["motion"] }) {
  const { drawing } = props;
  const host = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = host.current;
    if (element === null) return;
    (element.shadowRoot ?? element.attachShadow({ mode: "open" })).replaceChildren(document.importNode(drawing, true));
  }, [drawing]);
  return (
    <span className="plinth-widget__drawing" inert>
      <span ref={host} {...toldTo(props.widget, props.motion)} />
    </span>
  );
}

/**
 * What a button with a widget shows, over all of its face: the drawing of the widget, its value and the button's name.
 * The drawing only gives the figure; the texts are Plinth's, as those of any other button. Without a drawing there are
 * only the texts, and the name is seen though it is hidden if nothing else would be: a button is never blank for a
 * widget that is not there. `panel.css` puts the drawing beside them, over them or under them, by its shape and that of
 * the button, and makes the edge of the button beat in the alarm if the widget asks for it.
 */
export function WidgetCell({ widget, look, label, hideLabel, hasImage, motion, language }: WidgetCellProps) {
  const drawing = useMemo(() => drawingOf(look), [look]);
  const value = useWidgetValue(widget.value, language);
  const isBlank = drawing === null && hasImage !== true && (widget.hideValue || widget.value === null);
  return (
    <span className="plinth-widget" data-level={widget.level} data-beats={widget.beats ? "" : undefined} data-motion={motion}>
      <span
        className="plinth-widget__face"
        data-shape={drawing === null ? undefined : widget.shape}
        data-unit={widget.value?.unit}
        data-alone={hideLabel && widget.hideValue ? "" : undefined}
        style={{ "--rt-name-letters": longestWord(label) } as CSSProperties}
      >
        {drawing !== null && <Drawing drawing={drawing} widget={widget} motion={motion} />}
        <span className="plinth-button__text">
          <span className={widget.hideValue ? "plinth-visually-hidden" : "plinth-button__value"}>{value}</span>
          <span className={hideLabel && !isBlank ? "plinth-visually-hidden" : "plinth-button__label"} dir="auto">
            {label}
          </span>
        </span>
      </span>
    </span>
  );
}
