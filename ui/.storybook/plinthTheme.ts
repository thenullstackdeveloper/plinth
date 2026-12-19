import { create } from "storybook/theming";

import { version } from "../package.json";
import defaultTheme from "../src/testing/fixtures/themes/default.json";

/** The CSS variables of the `default` theme, as Rust writes them for the panel. */
const vars: Record<string, string> = defaultTheme.vars;

/** The value of one variable of `default`; a missing one breaks the build, not the colours. */
function token(name: string): string {
  const value = vars[name];
  if (value === undefined) throw new Error(`the default theme has no ${name}`);
  return value;
}

/**
 * Storybook's own window, dark and painted with the tokens of `default`. The
 * selected item takes the info tone's border: the gold accent, darkened as
 * Storybook darkens it, falls short of 4.5:1 under white text.
 */
export const plinthManagerTheme = create({
  base: "dark",
  appBg: token("--plinth-color-surface-base"),
  barBg: token("--plinth-color-surface-base"),
  appContentBg: token("--plinth-color-surface-raised"),
  textColor: token("--plinth-color-text-default"),
  appBorderColor: token("--plinth-color-border-default"),
  colorPrimary: token("--plinth-color-surface-accent"),
  colorSecondary: token("--plinth-color-tone-info-border"),
  // With no image, Storybook writes the title as HTML: the icon and the name,
  // both visible. With an image it would draw the image alone, the title only
  // as its alt text. The icon's path is relative: the published Storybook
  // lives under a sub-path, not at the root.
  brandTitle: `<img src="brand/128x128.png" alt="" width="24" height="24" style="vertical-align:middle;margin-right:8px">Plinth ${version}`,
  brandUrl: "https://github.com/thenullstackdeveloper/plinth",
  brandTarget: "_blank",
});

/** `#rrggbb` as its three channels, 0 to 255. */
function channels(hex: string): [number, number, number] {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as [number, number, number];
}

/** A colour with its HSL lightness lowered by `amount`, as Storybook's `darken` does. */
function darken(amount: number, hex: string): [number, number, number] {
  const [r, g, b] = channels(hex).map((c) => c / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const lightness = (max + min) / 2;
  const delta = max - min;
  let hue = 0;
  let saturation = 0;
  if (delta !== 0) {
    saturation = lightness > 0.5 ? delta / (2 - max - min) : delta / (max + min);
    if (max === r) hue = ((g - b) / delta + (g < b ? 6 : 0)) * 60;
    else if (max === g) hue = ((b - r) / delta + 2) * 60;
    else hue = ((r - g) / delta + 4) * 60;
  }
  const l = Math.min(1, Math.max(0, lightness - amount));
  const chroma = (1 - Math.abs(2 * l - 1)) * saturation;
  const x = chroma * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = l - chroma / 2;
  const sector = Math.floor(hue / 60) % 6;
  const [r1, g1, b1] = [
    [chroma, x, 0],
    [x, chroma, 0],
    [0, chroma, x],
    [0, x, chroma],
    [x, 0, chroma],
    [chroma, 0, x],
  ][sector];
  return [r1, g1, b1].map((c) => Math.round((c + m) * 255)) as [number, number, number];
}

/** The relative luminance of WCAG 2.x. */
function luminance([r, g, b]: [number, number, number]): number {
  const linear = (c: number) => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

/**
 * The contrast of the selected item of Storybook's sidebar: white text on
 * `colorSecondary` darkened by 0.18, what Storybook paints in its dark base.
 */
export function selectedContrast(): number {
  const background = luminance(darken(0.18, plinthManagerTheme.colorSecondary));
  return (1 + 0.05) / (background + 0.05);
}
