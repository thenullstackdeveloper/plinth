import type { Meta, StoryObj } from "@storybook/react-vite";
import type { CSSProperties } from "react";
import { expect, fn, waitFor } from "storybook/test";

import { BAR, GAUGE, inGigabytes, meterAt, placeIn, unfitIn } from "../../e2e/meters";
import { CPU_46, CPU_74, CPU_91, RADAR, radarSaying } from "../../e2e/radar";
import { lettersOverDrawing, windowsLetters } from "../../e2e/windowsLetters";
import type { ComponentDto, ThemeVars, WidgetDto } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { component, viewWith } from "../testing/views";
import { themeStyle } from "../theme";
import { PanelButton } from "./PageView";

/** The drawings Plinth brings, the same files the program reads. */
const drawings = import.meta.glob<string>("../../../plugins/performance-meter/looks/*.svg", { query: "?raw", import: "default" });

/** What its card says of each drawing, as far as its colours go. */
type CardLook = { id: string; warn_key?: boolean; parts: { id: string; on: "key" | "drawing"; type: string; from?: string; tone?: string }[] };
const cards = import.meta.glob<{ looks: CardLook[] }>("../../../plugins/performance-meter/plugin.json", { import: "default" });

type ThemeFixture = { vars: ThemeVars; tones: Record<string, ThemeVars> };
const themes = Object.entries(import.meta.glob<ThemeFixture>("../testing/fixtures/themes/*.json", { eager: true, import: "default" })).map(
  ([path, fixture]) => [path.replace(/^.*\/(.+)\.json$/, "$1"), fixture] as const,
);

/** The colours of the card, from `theme`, for a button with no tone. */
function paintedWith(theme: ThemeFixture, looks: CardLook[], widget: WidgetDto): { widget: WidgetDto; style: ThemeVars } {
  const look = looks.find(({ id }) => `performance-meter/${id}` === widget.look);
  if (look === undefined) throw new Error(`${widget.look} is not in its card`);
  const colours = look.parts.flatMap(({ id, on, from, tone }) => {
    if (on === "key" || from === undefined) return [];
    const name = `--plinth-${from.replaceAll(".", "-")}` as keyof ThemeVars;
    return [[id, tone === undefined ? theme.vars[name] : theme.tones[tone][name]]];
  });
  const isChanged = widget.level === "alarm" || (widget.level === "warn" && look.warn_key !== false);
  return {
    widget: { ...widget, parts: { ...widget.parts, ...Object.fromEntries(colours) } },
    style: isChanged ? theme.tones[widget.level === "alarm" ? "danger" : "warning"] : {},
  };
}

/** The colours of the level of `widget` in the default theme, as Rust sends them. */
const styleOf = ({ level, look }: WidgetDto): ThemeVars | undefined =>
  level === "alarm" ? defaultTheme.tones.danger : level === "warn" && look !== RADAR ? defaultTheme.tones.warning : undefined;

/** A key of `width` by `height` of a page that fills the window. */
function Key(props: { widget: WidgetDto; label: string; size: readonly [number, number]; hideLabel?: boolean; style?: ThemeVars }) {
  const { widget, label, hideLabel, size } = props;
  const shown: ComponentDto = { ...component("key", label), actionKind: "none", enabled: false, widget, hideLabel };
  return (
    <div className="page-slide">
      <div data-mode="fill" data-testid="key" style={{ display: "grid", width: size[0], height: size[1] }}>
        <PanelButton
          component={shown}
          label={label}
          allowImage={false}
          style={themeStyle(props.style ?? styleOf(widget) ?? {}) as CSSProperties}
          onPress={() => {}}
        />
      </div>
    </div>
  );
}

// A key with each of the drawings of Performance Meter, as the panel draws it: its levels, its sizes and its themes.
const meta = {
  title: "Components/PanelButton with a widget",
  component: PanelButton,
  args: { component: component("key", "CPU"), label: "CPU", allowImage: false, onPress: fn() },
  // They take more room than the window.
  parameters: { layout: "fullscreen" },
  loaders: [
    async () => {
      const found = await Promise.all(Object.entries(drawings).map(async ([path, load]) => [path.replace(/^.*\/(.+)\.svg$/, "performance-meter/$1"), await load()]));
      const looks = Object.fromEntries(found) as Record<string, string>;
      // Nothing moves: what is looked at is where everything is.
      usePanelStore.setState({ ...usePanelStore.getInitialState(), looks, view: { ...viewWith([[]]), motion: "reduced" } }, true);
      const [card] = await Promise.all(Object.values(cards).map((load) => load()));
      return { looks: card.looks };
    },
  ],
} satisfies Meta<typeof PanelButton>;

export default meta;
type Story = StoryObj<typeof meta>;

const ROW: CSSProperties = { display: "flex", flexWrap: "wrap", alignItems: "flex-end", gap: 16, padding: 16 };
/** What holds the rows of a story: as tall as they are, which is more than the window. */
const ALL: CSSProperties = { alignSelf: "flex-start", width: "100%", backgroundColor: "var(--plinth-color-panel-background)" };

/** The keys of a story, once each has its drawing. */
async function keysIn(canvasElement: HTMLElement): Promise<HTMLElement[]> {
  const keys = [...canvasElement.querySelectorAll<HTMLElement>("[data-testid=key] > .plinth-button")];
  const without = () => keys.filter((key) => placeIn(key) === null && unfitIn(key)[0] === "there is no drawing").length;
  await waitFor(() => expect(without()).toBe(0));
  return keys;
}

/** Normal, warning, alarm and no reading, in a wide key. */
const levelsOf = (look: typeof GAUGE | typeof BAR): Story => ({
  render: () => (
    <div style={{ ...ALL, ...ROW }}>
      {[46, 74, 91, null].map((percent) => (
        <Key key={percent} widget={meterInTheme(look, percent)} label="CPU" size={[216, 107]} />
      ))}
    </div>
  ),
  play: async ({ canvasElement }) => {
    const keys = await keysIn(canvasElement);
    await expect(keys.map((key) => key.innerText.replace(/\s+/g, " ").trim()).map((text) => text.replace(/ ?CPU ?/, ""))).toEqual(["46%", "74%", "91%", "–"]);
    const colours = keys.map((key) => getComputedStyle(key).backgroundColor);
    await expect(new Set(colours.slice(0, 3)).size).toBe(3);
    await expect(colours[3]).toBe(colours[0]);
    await expect(keys.map((key) => placeIn(key))).toEqual(Array(4).fill(look === BAR ? "under" : "beside"));
  },
});

/** In the colours of the default theme. */
function meterInTheme(look: typeof GAUGE | typeof BAR, percent: number | null): WidgetDto {
  const icon = "--plinth-color-button-icon-rest";
  const parts = { fill: defaultTheme.vars[icon], fill_warn: defaultTheme.tones.warning[icon], fill_alarm: defaultTheme.tones.danger[icon] };
  return { ...meterAt(look, percent), parts };
}

export const Gauge: Story = { name: "Gauge", ...levelsOf(GAUGE) };
export const Bar: Story = { name: "Bar", ...levelsOf(BAR) };

/** The smallest key there is unless the theme asks for less, and those of the sheet the drawings come from. */
const SIZES = [[64, 64], [68, 65], [145, 138], [216, 107], [440, 220]] as const;
const LOOKS = [RADAR, GAUGE, BAR] as const;

/** `look` at 100 %. */
const fullOf = (look: (typeof LOOKS)[number]): WidgetDto => {
  const numbers = { fill: 100, points: 10, mark: 0, warn: 70, alarm: 80 };
  return look === RADAR ? radarSaying({ level: "alarm", numbers, value: { text: "100", unit: "percent" } }) : meterInTheme(look, 100);
};

/** Where the drawing goes in a key of `size`. */
const placeOf = (look: string, [width, height]: readonly [number, number]) => (look === BAR ? "under" : width / height >= 1.5 ? "beside" : "over");

export const Sizes: Story = {
  name: "Sizes",
  render: () => (
    <div style={ALL}>
      {LOOKS.map((look) => (
        <div key={look} style={ROW}>
          {SIZES.map((size) => (
            <Key key={size[0]} widget={look === RADAR ? CPU_74 : meterInTheme(look, 74)} label="CPU" size={size} />
          ))}
        </div>
      ))}
    </div>
  ),
  play: async ({ canvasElement }) => {
    const keys = await keysIn(canvasElement);
    const all = LOOKS.flatMap((look) => SIZES.map((size) => ({ look, size })));
    await expect(keys.map((key, i) => `${all[i].look} ${all[i].size}: ${placeIn(key)}`)).toEqual(
      all.map(({ look, size }) => `${look} ${size}: ${placeOf(look, size)}`),
    );
    await expect(keys.flatMap((key, i) => unfitIn(key).map((what) => `${all[i].look} ${all[i].size}: ${what}`))).toEqual([]);
  },
};

/** What somebody may call it, the longest of the ten languages among them: of one word, and of several. */
const NAMES = ["CPU", "Speicherauslastung", "Использование памяти", "Utilisation de la mémoire"];

type Shown = { label: string; widget: WidgetDto; hideLabel?: boolean; size: readonly [number, number] };

/** `look` in each of `sizes` with all that may be read on it. */
function combinations(look: (typeof LOOKS)[number], sizes: readonly (readonly [number, number])[], names: readonly string[]): Shown[] {
  const full = fullOf(look);
  const shown: Omit<Shown, "size">[] = [
    ...names.flatMap((label) => [
      { label, widget: full },
      { label, widget: inGigabytes(full, "127,8") },
      { label, widget: { ...full, hideValue: true } },
    ]),
    { label: NAMES[1], widget: full, hideLabel: true },
    { label: NAMES[1], widget: inGigabytes(full, "127,8"), hideLabel: true },
    { label: NAMES[1], widget: { ...full, hideValue: true }, hideLabel: true },
  ];
  return sizes.flatMap((size) => shown.map((one) => ({ ...one, size })));
}

const whatIs = ({ size, widget, label, hideLabel }: Shown): string =>
  `${size.join(" × ")}, ${hideLabel ? "no name" : label}, ${widget.hideValue ? "no value" : widget.value?.unit === "gb" ? "GB" : "%"}`;

/** What is wrong with how `key`, which shows `shown`, fits. */
function misfitsOf(key: HTMLElement, look: string, shown: Shown): string[] {
  const { size, widget, label, hideLabel } = shown;
  const place = placeIn(key);
  const isPlaced = (widget.hideValue && hideLabel) || place === placeOf(look, size);
  const mayBeCut = size[0] < 100 && /\s/.test(label);
  const unfit = unfitIn(key).filter((each) => !(mayBeCut && each === `«${label}» is cut`));
  return [...unfit, ...(isPlaced ? [] : [`the drawing is ${place}`])].map((each) => `${whatIs(shown)}: ${each}`);
}

/**
 * `look` in each size with all that may be read on it: nothing goes out, is cut, or is over the rest. In the two
 * smallest there is no room for a name of several long words, which ends in an ellipsis as in any other button: the
 * number and the drawing are whole there too.
 */
function fitsIn(look: (typeof LOOKS)[number]): Story {
  const all = combinations(look, SIZES, NAMES);
  return {
    tags: ["!dev", "!autodocs"],
    render: () => (
      <div style={{ ...ALL, ...ROW }}>
        {all.map((one, i) => (
          <Key key={i} {...one} />
        ))}
      </div>
    ),
    play: async ({ canvasElement }) => {
      const keys = await keysIn(canvasElement);
      await expect(keys).toHaveLength(all.length);
      await expect(keys.flatMap((key, i) => misfitsOf(key, look, all[i]))).toEqual([]);
    },
  };
}

export const RadarFits: Story = fitsIn(RADAR);
export const GaugeFits: Story = fitsIn(GAUGE);
export const BarFits: Story = fitsIn(BAR);

/** The letters of Windows, and some a little wider, for what another font or another version of it may take. */
const LETTERS = [windowsLetters(), windowsLetters(1.06)];

/**
 * As {@link fitsIn}, with each of {@link LETTERS}, which are wider and taller than those of a Mac, and in a small fixed
 * key too: nor does the box of a letter go over the drawing.
 */
function fitsInWindows(look: (typeof LOOKS)[number]): Story {
  const sizes = [...SIZES, [80, 80] as const];
  const all = LETTERS.flatMap((letters) => combinations(look, sizes, [...NAMES, "CPU Speicherauslastung"]).map((one) => ({ ...one, letters })));
  return {
    tags: ["!dev", "!autodocs"],
    render: () => (
      <div style={{ ...ALL, ...ROW }}>
        <style>{LETTERS.map(({ css }) => css).join("\n")}</style>
        {all.map(({ letters, ...one }, i) => (
          <div key={i} style={themeStyle({ "--plinth-font-label-family": letters.family }) as CSSProperties}>
            <Key {...one} />
          </div>
        ))}
      </div>
    ),
    play: async ({ canvasElement }) => {
      const keys = await keysIn(canvasElement);
      await expect(keys).toHaveLength(all.length);
      // Those asked for, and not others in their place.
      for (const { family } of LETTERS) for (const weight of [600, 900]) await expect(await document.fonts.load(`${weight} 16px ${family}`)).toHaveLength(1);
      await document.fonts.ready;
      await expect(keys.flatMap((key, i) => [...misfitsOf(key, look, all[i]), ...lettersOverDrawing(key).map((what) => `${whatIs(all[i])}: ${what}`)].map((what) => `${all[i].letters.family}, ${what}`))).toEqual([]);
    },
  };
}

export const RadarFitsInWindows: Story = fitsInWindows(RADAR);
export const GaugeFitsInWindows: Story = fitsInWindows(GAUGE);
export const BarFitsInWindows: Story = fitsInWindows(BAR);

export const Themes: Story = {
  name: "Themes",
  render: (_, { loaded }) => (
    <div style={ALL}>
      {themes.map(([name, theme]) => (
        <section key={name} aria-label={name} style={{ ...ROW, ...themeStyle(theme.vars), backgroundColor: "var(--plinth-color-panel-background)" }}>
          {[[CPU_46, CPU_74, CPU_91], ...([GAUGE, BAR] as const).map((look) => [46, 74, 91].map((percent) => meterAt(look, percent)))].flat().map((widget, i) => (
            <Key key={i} {...paintedWith(theme, (loaded as { looks: CardLook[] }).looks, widget)} label="CPU" size={[180, 90]} />
          ))}
        </section>
      ))}
    </div>
  ),
  play: async ({ canvasElement }) => {
    const keys = await keysIn(canvasElement);
    await expect(keys).toHaveLength(themes.length * 9);
    await expect(keys.flatMap((key) => unfitIn(key))).toEqual([]);
  },
};
