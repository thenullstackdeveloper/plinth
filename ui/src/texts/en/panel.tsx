/** What the panel says. */
export const panel = {
  /** The question before Plinth closes. */
  quit: {
    title: "Quit Plinth?",
    text: "The panel closes and stops sending keys.",
    cancel: "Cancel",
    confirm: "Quit",
  },
  /** The question before another template takes the place of the one of an application. */
  question: {
    title: (asked: string): string => `Change to \`${asked}\`?`,
    text: (app: string, uses: string): string => `${app} uses \`${uses}\`.`,
    keep: (onPanel: string): string => `Keep \`${onPanel}\``,
    change: "Change",
  },
  /** What did not work, on the error strip. */
  failed: {
    press: (button: string): string => `"${button}" did not work`,
    page: "The page did not change",
    load: "The panel did not load",
    plugin: (name: string): string => `Plinth turned off ${name}`,
  },
  /** A template that does not load, on its card. */
  templateError: {
    title: (name: string): string => `\`${name}\` did not load`,
    close: "Close",
  },
  /** What a screen reader says of a widget whose value cannot be read, and of the level of one, after its value. */
  noValue: "no reading",
  levelSaid: (level: "warn" | "alarm"): string => (level === "warn" ? "warning" : "alarm"),
  /** What a screen reader says of the two parts of the panel, and of where the page on screen sits. */
  page: "Page",
  sidebar: "Sidebar",
  where: {
    page: (page: number, pages: number): string => `Page ${page} of ${pages}`,
    pageNamed: (page: number, pages: number, name: string): string => `Page ${page} of ${pages}: ${name}`,
    folder: (path: string): string => `Folder ${path}`,
    folderNamed: (path: string, name: string): string => `Folder ${path}: ${name}`,
    folderPage: (path: string, page: number, pages: number): string => `Folder ${path}, page ${page} of ${pages}`,
    folderPageNamed: (path: string, page: number, pages: number, name: string): string => `Folder ${path}, page ${page} of ${pages}: ${name}`,
  },
};
