/** The WCAG 2.x relative luminance of `#rrggbb`, from 0 to 1. */
function luminance(hex: string): number {
  if (!/^#[0-9a-f]{6}$/i.test(hex)) throw new Error(`not a #rrggbb colour: ${hex}`);
  const linear = (i: number) => {
    const v = parseInt(hex.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(1) + 0.7152 * linear(3) + 0.0722 * linear(5);
}

/**
 * The WCAG 2.x contrast ratio of two `#rrggbb` colours, in either order: from
 * 1, the same luminance, to 21, black and white. The same formula as the
 * domain's `contrast` in Rust.
 */
export function contrastRatio(a: string, b: string): number {
  const [la, lb] = [luminance(a), luminance(b)];
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

/**
 * `fg`, `#rrggbb` or `#rrggbbaa`, painted over the opaque `bg`: the
 * `#rrggbb` the eye sees. Source over, channel by channel, rounded like the
 * domain's `Rgba8::over` in Rust.
 */
export function composite(fg: string, bg: string): string {
  if (!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(fg)) throw new Error(`not a #rrggbb or #rrggbbaa colour: ${fg}`);
  if (!/^#[0-9a-f]{6}$/i.test(bg)) throw new Error(`not a #rrggbb colour: ${bg}`);
  const byte = (hex: string, i: number) => parseInt(hex.slice(i, i + 2), 16);
  const alpha = fg.length === 9 ? byte(fg, 7) : 255;
  return `#${[1, 3, 5]
    .map((i) => Math.round((byte(fg, i) * alpha + byte(bg, i) * (255 - alpha)) / 255))
    .map((channel) => channel.toString(16).padStart(2, "0"))
    .join("")}`;
}
