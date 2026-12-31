import type { EditorImage, MovingPictures, PictureCopy, TemplateImages } from "./adapters/panelApi";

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

/** The copy that is painted of an image that moves, with motion `reduced` or with `moving` chosen; null for the image itself. */
export function copyPainted(reduced: boolean, moving: MovingPictures): PictureCopy | null {
  if (reduced || moving === "performance") return "still";
  return moving === "balanced" ? "balanced" : null;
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
  const copy = copyPainted(reduced, moving);
  if (copy === null) return images;
  const painted: TemplateImages = { ...images };
  for (const id of Object.keys(images)) {
    const other = `${id}-${copy}`;
    if (Object.hasOwn(images, other)) painted[id] = images[other];
  }
  return painted;
}

/**
 * The images of the small panel of the settings as the panel paints its own (`paintedImages`), with the `copies`
 * that are painted now, each by the URI of its image. One whose copy has not come is as it is; or, while nothing may
 * move (`isHeld`), it is not painted at all, not even for an instant.
 */
export function paintedEditorImages(
  images: Record<string, EditorImage>,
  copies: ReadonlyMap<string, string>,
  isHeld = false,
): Record<string, EditorImage> {
  if (copies.size === 0 && !isHeld) return images;
  const painted = (image: EditorImage) => copies.get(image.uri) ?? (isHeld && image.moves === true ? "" : image.uri);
  return Object.fromEntries(Object.entries(images).map(([key, image]) => [key, { ...image, uri: painted(image) }]));
}
