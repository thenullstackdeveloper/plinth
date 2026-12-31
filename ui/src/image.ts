import type { EditorImage, MovingPictures, TemplateImages } from "./adapters/panelApi";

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
 * The images to paint: with motion `reduced`, or with `performance`, each id that
 * has a still one (its `-still`, which Rust adds for an animated image: the first
 * frame of a GIF, an APNG or a WebP, as a PNG, or an SVG held at its first
 * instant) mapped to it; with `balanced`, each that has a slowed one (its
 * `-balanced`, for those that can be slowed), to that one. Everything else
 * stays, and with nothing to change it is `images` itself.
 */
export function paintedImages(images: TemplateImages, reduced: boolean, moving: MovingPictures): TemplateImages {
  if (!reduced && moving === "quality") return images;
  const copy = reduced || moving === "performance" ? "still" : "balanced";
  const painted: TemplateImages = { ...images };
  for (const id of Object.keys(images)) {
    const other = `${id}-${copy}`;
    if (Object.hasOwn(images, other)) painted[id] = images[other];
  }
  return painted;
}

/**
 * The images of the small panel of the settings as the panel paints its own (`paintedImages`): each has its
 * still one with it, and its slowed one, if there is any yet, is in `slowed`, by its own URI.
 */
export function paintedEditorImages(
  images: Record<string, EditorImage>,
  reduced: boolean,
  moving: MovingPictures,
  slowed: ReadonlyMap<string, string>,
): Record<string, EditorImage> {
  if (!reduced && moving === "quality") return images;
  const isStill = reduced || moving === "performance";
  const copyOf = (image: EditorImage) => (isStill ? image.still : slowed.get(image.uri));
  return Object.fromEntries(Object.entries(images).map(([key, image]) => [key, { ...image, uri: copyOf(image) ?? image.uri }]));
}
