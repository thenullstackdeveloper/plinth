import type { EditorImage, Look, Picture } from "./adapters/panelApi";

/** The look of a button that has none of its own. */
export const NO_LOOK: Look = { icon: null, image: null, hideLabel: false, tone: null, style: {}, sublabel: null };

/** Whether it has anything of its own. */
export function hasLook({ icon, image, hideLabel, tone, style, sublabel }: Look): boolean {
  return icon !== null || image !== null || hideLabel || tone !== null || Object.keys(style).length > 0 || sublabel !== null;
}

/** What a picture is called among the images: what the template writes, or `new:7` for one that is not saved. */
export function pictureKey(picture: Picture): string {
  if (picture.kind === "named") return picture.name;
  return picture.kind === "file" ? picture.path : `new:${picture.id}`;
}

/** What a button is drawn with where there is room for one thing: its icon or, without one, its image. */
export function drawingOf(images: Record<string, EditorImage>, look: Look): EditorImage | undefined {
  const picture = look.icon ?? look.image;
  return picture === null ? undefined : images[pictureKey(picture)];
}
