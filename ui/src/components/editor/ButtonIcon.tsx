import type { EditorImage } from "../../adapters/panelApi";
import { safeImageSrc } from "../../image";

export interface ButtonIconProps {
  image: EditorImage | undefined;
}

/** The icon of a button, small: one Plinth brings, in the colour of the text, or an image as it is. */
export function ButtonIcon({ image }: ButtonIconProps) {
  const uri = safeImageSrc(image?.uri);
  if (image === undefined || uri === null) return null;
  if (!image.mask) return <img className="editor-icon" src={uri} alt="" draggable={false} />;
  return <span className="editor-icon editor-icon--mask" style={{ maskImage: `url("${uri}")` }} />;
}
