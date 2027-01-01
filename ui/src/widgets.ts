import type { EditButton, EditReads, EditWidget, LooksDto, WidgetCardDto } from "./adapters/panelApi";
import { hasOwn } from "./buttonStates";

/** The widget that measures the CPU and the memory. */
const METER = "performance-meter";

/** What Plinth calls a button that measures each thing, in every language. */
export const PLINTHS_NAME: Record<EditReads["measure"], string> = { cpu: "CPU", memory: "RAM" };

/** Something a button has and a widget does not take: its second text, its icon, and what it has past each limit. */
export type Lost = "secondText" | "icon" | "limits";

/** Whether `button` can be a widget: it shows the CPU or the memory as a text, on a page. */
export function canBeWidget({ reads, widget, place }: EditButton): boolean {
  return reads != null && widget == null && place.kind === "page";
}

/** What of `button` goes once it is a widget: only what it has. */
export function lostAsWidget({ look, faces }: EditButton): Lost[] {
  return [
    ...(look.sublabel === null ? [] : ["secondText" as const]),
    ...(look.icon === null ? [] : ["icon" as const]),
    ...(faces.some(hasOwn) ? ["limits" as const] : []),
  ];
}

/** Which things `button` no longer does past a limit once it is a widget: to look otherwise, to say another text and to send other keys. */
export function lostAtLimits({ faces }: EditButton): { looks: boolean; says: boolean; sends: boolean } {
  return {
    looks: faces.some(({ look }) => look.icon !== null || look.image !== null || look.tone !== null || Object.keys(look.style).length > 0),
    // One it has only in other languages is without a name here, and with the language it is in.
    says: faces.some(({ label, labelLanguage, look }) => label !== null || labelLanguage !== null || look.sublabel !== null),
    sends: faces.some(({ tap }) => tap !== null),
  };
}

/** Where a name says the value. */
const VALUE = "{value}";

/** The units that go with a value in any language. */
const UNITS = ["%", "％", "{unit}", "GB"];

/** What a gigabyte is in the languages that do not say `GB`, as the panel writes it. */
export const GIGABYTES: Record<string, string> = { fr: "Go", br: "Go", fi: "Gt", ru: "ГБ", uk: "ГБ", be: "ГБ", kk: "ГБ" };

/** What parts two things in a name, or is a space, at an end of it: there it says nothing. */
const LOOSE_AT_ENDS = /^[\s:：;；,，、·•・|｜/\-–—=]+|[\s:：;；,，、·•・|｜/\-–—=]+$/gu;

/** `after`, what a name in `language` says after the value, without the unit it starts with. */
function withoutUnit(after: string, language: string | null): string {
  const ofLanguage = language === null ? Object.values(GIGABYTES) : [GIGABYTES[language.split("-")[0]] ?? "GB"];
  const beside = after.trimStart();
  // `Go` is not one in `Gold`.
  const unit = [...UNITS, ...ofLanguage].find((one) => beside.startsWith(one) && !(/\p{L}$/u.test(one) && /^[\p{L}\p{N}]/u.test(beside.slice(one.length))));
  return unit === undefined ? after : beside.slice(unit.length);
}

/** `before` and `after` together, with one space where each had its own. */
const joined = (before: string, after: string) => before + (/\s$/u.test(before) ? after.trimStart() : after);

/**
 * `name` without the value, its unit and what parted it from the rest, as a button with a widget is called: the widget
 * says its value. Empty if it said no more; one that does not say it is as it was. `language` is the one it is in, or
 * null if it is the same in all of them. Rust does the same in the file, in every language: `widget_name.rs`.
 */
function withoutValue(name: string, language: string | null): string {
  if (!name.includes(VALUE)) return name;
  const [first, ...rest] = name.split(VALUE);
  const without = rest.reduce((before, after) => joined(before, withoutUnit(after, language)), first);
  return without
    .split(/\(\)|\[\]|（）/u)
    .reduce(joined)
    .replace(LOOSE_AT_ENDS, "");
}

/** What `widget` measures, if it is one that Plinth gives a name to. */
function measureOf({ name, params }: Pick<EditWidget, "name" | "params">): EditReads["measure"] | null {
  const measure = params.measure ?? "cpu";
  return name === METER && (measure === "cpu" || measure === "memory") ? measure : null;
}

/** `button`, which shows the CPU or the memory as a text, as a widget of `card` that measures the same. */
export function toWidget(button: EditButton, card: WidgetCardDto): EditButton {
  const { reads, ...rest } = button;
  if (reads == null) return button;
  const params = { measure: reads.measure, ...(reads.unit === "gb" && { unit: "gb" }) };
  return {
    ...rest,
    label: withoutValue(button.label, button.labelLanguage) || PLINTHS_NAME[reads.measure],
    faces: [],
    look: { ...button.look, icon: null, sublabel: null },
    widget: { name: card.id, look: card.looks[0]?.id ?? null, params, hideValue: false },
  };
}

/** What a button more with the widget of `card` has: it measures the CPU, with the first look. */
export function newWidget(card: WidgetCardDto): Pick<EditButton, "label" | "shows" | "widget"> {
  const params = { measure: "cpu" };
  return { label: PLINTHS_NAME.cpu, shows: true, widget: { name: card.id, look: card.looks[0]?.id ?? null, params, hideValue: false } };
}

/** `button` with `its` in its widget. Its name goes with what it measures, if it is the one of Plinth. */
export function withWidget(button: EditButton, its: Partial<Pick<EditWidget, "look" | "params" | "hideValue">>): EditButton {
  const { widget } = button;
  if (widget == null) return button;
  const next = { ...widget, ...its };
  const [was, is] = [measureOf(widget), measureOf(next)];
  const isPlinths = was !== null && is !== null && button.label === PLINTHS_NAME[was];
  return { ...button, ...(isPlinths && { label: PLINTHS_NAME[is] }), widget: next };
}

/** The one of `cards` that `widget` is of; none when this Plinth does not have it. */
export const cardOf = (cards: WidgetCardDto[], widget: Pick<EditWidget, "name">): WidgetCardDto | undefined => cards.find(({ id }) => id === widget.name);

/** What the button measures, in the language of `cards`; null when it has no widget of theirs. */
export function measured({ widget }: EditButton, cards: WidgetCardDto[]): string | null {
  const param = widget == null ? undefined : cardOf(cards, widget)?.params.find(({ id }) => id === "measure");
  if (widget == null || param === undefined) return null;
  const chosen = param.of.find(({ id }) => id === (widget.params.measure ?? param.default)) ?? param.of.find(({ id }) => id === param.default);
  return chosen?.label ?? null;
}

/** The drawing of each look of `cards`, an SVG, by what `WidgetDto.look` calls it. */
export const drawingsOf = (cards: WidgetCardDto[]): Record<string, string> =>
  Object.fromEntries(cards.flatMap((card) => card.looks.map((look) => [`${card.id}/${look.id}`, look.drawing])));

/** What the widget of `button` puts behind its key in the place of its image: null for nothing, and undefined when it changes none. */
export const glassOf = (looks: LooksDto | null, { id, widget }: EditButton): string | null | undefined =>
  widget == null ? undefined : looks?.widgetKeys?.[id]?.image;

/** `widget` with its fields and its settings always in the same order: Rust sends them in one of its own. */
export const inOneOrder = ({ name, look, params, hideValue }: EditWidget): EditWidget => ({
  name,
  look,
  params: Object.fromEntries(Object.entries(params).sort(([a], [b]) => (a < b ? -1 : 1))),
  hideValue,
});
