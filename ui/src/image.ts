/**
 * The only image sources the panel paints: a PNG, a WebP, a JPEG, a GIF or
 * an SVG inlined as base64. Nothing that could fetch (`https:`, a path) or
 * run (`javascript:`), and no space, quote or parenthesis that could break
 * out of a `url("…")`. An SVG is only ever painted as an `<img>` or a CSS
 * background, where the engine runs none of its scripts and loads nothing
 * outside it; its markup never enters the page.
 */
const SAFE_IMAGE = /^data:image\/(png|webp|jpeg|gif|svg\+xml);base64,[A-Za-z0-9+/]+={0,2}$/;

/**
 * `uri` if it is an image the panel may paint, otherwise `null`. Rust only
 * sends such URIs; this is the last barrier before the page.
 */
export function safeImageSrc(uri: string | null | undefined): string | null {
  return typeof uri === "string" && SAFE_IMAGE.test(uri) ? uri : null;
}
