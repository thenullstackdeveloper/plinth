import type { ButtonLookDto, EditAction, EditorImage, EditTemplate, Look, LooksDto, PartValue, Picked, Picture } from "./adapters/panelApi";

/** The look of a button that has none of its own. */
export const NO_LOOK: Look = { icon: null, image: null, hideLabel: false, tone: null, style: {}, sublabel: null };

/** What a picture is called among the images: what the template writes, or `new:7` for one that is not saved. */
export function pictureKey(picture: Picture): string {
  if (picture.kind === "named") return picture.name;
  return picture.kind === "file" ? picture.path : `new:${picture.id}`;
}

/** What the files of the new pictures are called, by their number: Rust never gives a number to two of them. */
const chosenNames = new Map<number, string>();

/** The picture that was just chosen, whose name is kept for `pictureName`. */
export function newPicture({ id, name }: Picked): Picture {
  chosenNames.set(id, name);
  return { kind: "new", id };
}

/** The drawing of a picture that was just chosen, which says if it moves. */
export function drawingOfPicked({ uri, moves }: Picked): EditorImage {
  return { uri, mask: false, ...(moves === true && { moves }) };
}

/** What a picture is called for people: the name of its file, or that of an icon of Plinth. */
export function pictureName(picture: Picture): string {
  if (picture.kind === "new") return chosenNames.get(picture.id) ?? "";
  return picture.kind === "file" ? picture.path.slice(picture.path.lastIndexOf("/") + 1) : picture.name;
}

/** What a button is drawn with where there is room for one thing: its icon or, without one, its image. */
export function drawingOf(images: Record<string, EditorImage>, look: Look): EditorImage | undefined {
  const picture = look.icon ?? look.image;
  return picture === null ? undefined : images[pictureKey(picture)];
}

/** The eight colours of a button, by their names in the texts, each with its token. */
export const COLOURS = [
  ["rest", "color.button.background.rest"],
  ["pressed", "color.button.background.pressed"],
  ["text", "color.button.text.rest"],
  ["icon", "color.button.icon.rest"],
  ["border", "color.button.border"],
  ["halo", "color.button.halo.rest"],
  ["shadow", "color.button.shadow"],
  ["disc", "color.button.chip.background.rest"],
] as const;

/** The background of a button while it is touched. */
export const PRESSED = "color.button.background.pressed";

/** The disc behind the icon of a button. */
export const DISC = "color.button.chip.background.rest";

/** The custom property of the panel for a token. */
export const propertyOf = (token: string): string => `--plinth-${token.replaceAll(".", "-")}`;

/** Whether a colour can be translucent: a text or an icon has to be opaque, as `must_be_opaque` says in Rust. */
export const takesOpacity = (token: string): boolean => !token.split(".").some((part) => part === "text" || part === "icon");

/** How the button `id` looks among `looks`, or its state `face`. */
export function lookOf(looks: LooksDto | null, id: string, face: number | null = null): ButtonLookDto | undefined {
  return looks?.buttons.find((one) => one.button === id && one.face === face);
}

/** `look` with `colour` for the token, or without one of its own for null. They are always in the order of their tokens. */
export function withColour(look: Look, token: string, colour: string | null): Look {
  const others = Object.entries(look.style).filter(([one]) => one !== token);
  const all: [string, string][] = colour === null ? others : [...others, [token, colour]];
  return { ...look, style: Object.fromEntries(all.sort(([a], [b]) => (a < b ? -1 : 1))) };
}

/** Whether it quits: the panel always has a word to call such a button. */
export const isQuit = (action: EditAction | null): boolean => action?.kind === "app" && action.action === "app.quit";

/** Whether nothing is seen on the button: its name is hidden, and it has no icon or image. */
export function isBlank({ hideLabel, icon, image }: Look): boolean {
  return hideLabel && icon === null && image === null;
}

/** `template` with the file each new picture is now, by its number, in the place of the picture. */
export function settled(template: EditTemplate, pictures: Record<string, string>): EditTemplate {
  // The same one if nothing changes: another one would be a change of the draft.
  if (Object.keys(pictures).length === 0) return template;
  const one = (picture: Picture | null): Picture | null => {
    const path = picture?.kind === "new" ? pictures[picture.id] : undefined;
    return path === undefined ? picture : { kind: "file", path };
  };
  const look = (its: Look): Look => ({ ...its, icon: one(its.icon), image: one(its.image) });
  // The file of a widget names nothing out of its folder: one that has its file elsewhere is still new there.
  const part = (widget: string, value: PartValue): PartValue => {
    const image = value.kind === "image" ? one(value.image) : null;
    return image?.kind === "file" && image.path.startsWith(`widgets/${widget}/`) ? { kind: "image", image } : value;
  };
  const inEach = <T, U>(all: Record<string, T>, to: (value: T, name: string) => U) => Object.fromEntries(Object.entries(all).map(([name, value]) => [name, to(value, name)]));
  return {
    ...template,
    ...(template.widgetLooks !== undefined && { widgetLooks: inEach(template.widgetLooks, (looks, widget) => inEach(looks, (parts) => inEach(parts, (value) => part(widget, value)))) }),
    pages: template.pages.map((page) => ({ ...page, background: one(page.background) })),
    background: one(template.background),
    panelBackground: one(template.panelBackground),
    buttons: template.buttons.map((button) => ({
      ...button,
      look: look(button.look),
      faces: button.faces.map((face) => ({ ...face, look: look(face.look) })),
    })),
  };
}
