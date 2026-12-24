import type { TemplateImages } from "./adapters/panelApi";

/**
 * The only image sources the panel paints: a PNG, a WebP, a JPEG, a GIF or
 * an SVG inlined as base64. Nothing that could fetch (`https:`, a path) or
 * run (`javascript:`), and no space, quote or parenthesis that could break
 * out of a `url("…")`. An SVG is only ever painted as an `<img>`, a CSS
 * background or a CSS mask (an icon Plinth brings by name), where the engine
 * runs none of its scripts and loads nothing outside it; its markup never
 * enters the page.
 */
const SAFE_IMAGE = /^data:image\/(png|webp|jpeg|gif|svg\+xml);base64,[A-Za-z0-9+/]+={0,2}$/;

/**
 * `uri` if it is an image the panel may paint, otherwise `null`. Rust only
 * sends such URIs; this is the last barrier before the page.
 */
export function safeImageSrc(uri: string | null | undefined): string | null {
  return typeof uri === "string" && SAFE_IMAGE.test(uri) ? uri : null;
}

/**
 * The images to paint: `images` as they are, or, with `reduced`, each id
 * that has a still one (its `-still`, which Rust adds for an animated image:
 * the first frame of a GIF, an APNG or a WebP, as a PNG, or an SVG held at its
 * first instant) mapped to it instead. Everything else stays.
 */
export function stillImages(images: TemplateImages, reduced: boolean): TemplateImages {
  if (!reduced) return images;
  const painted: TemplateImages = { ...images };
  for (const id of Object.keys(images)) {
    const still = `${id}-still`;
    if (Object.hasOwn(images, still)) painted[id] = images[still];
  }
  return painted;
}
