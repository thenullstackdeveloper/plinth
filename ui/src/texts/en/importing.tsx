import type { ReactNode } from "react";

import { plural } from "../plural";

/** What the window of a Stream Deck profile being imported says. */
export const importing = {
  title: "Import Stream Deck profile",
  /** The template it makes, by the counts of its pages and its buttons. */
  becomes: (profile: ReactNode, template: ReactNode, pages: number, buttons: number): ReactNode => (
    <>
      {profile} becomes the template {template}, with {plural("en", pages, { one: `${pages} page`, other: `${pages} pages` })}{" "}
      and {plural("en", buttons, { one: `${buttons} button`, other: `${buttons} buttons` })}.
    </>
  ),
  nothing: (profile: ReactNode): ReactNode => (
    <>
      {profile} has nothing Plinth can import, so it makes no template. Save its report to keep everything left out, with
      why.
    </>
  ),
  everything: "Everything in the profile is imported.",
  shortcuts: "Shortcuts are imported as the profile sends them: an app in another language may use other keys.",
  lost: "Left out",
  changed: "Changed",
  contrast: "Contrast",
  untitled: "Untitled",
  cell: (page: string, row: string, col: string): string => `${page}, row ${row}, column ${col}`,
  launchers: {
    title: "Launchers",
    hint: "Keys of the template open these. Import adds them all to your launchers.json, and shows only the ones you tick.",
    warning: "Opens something outside Plinth",
  },
  importedHere: (path: ReactNode): ReactNode => <>Imported to {path}. It is in My templates, in the tray menu.</>,
  importedElsewhere: (path: ReactNode): ReactNode => (
    <>Imported to {path}. To pick it in the tray, move it to My templates (Open templates folder).</>
  ),
  saved: (path: ReactNode): ReactNode => <>Saved to {path}.</>,
  cancel: "Cancel",
  accept: "Import",
  saveReport: "Save report…",
  close: "Close",
};
