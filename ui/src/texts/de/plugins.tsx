import type { Texts } from "..";
import { plural } from "../plural";

export const plugins: Texts["plugins"] = {
  none: "Plinth hat keine Plugins.",
  byPlinth: "Von Plinth",
  on: "Ein",
  off: "Aus",
  turnedOff: "Plinth hat es ausgeschaltet.",
  tryAgain: "Schalte es ein, um es noch einmal zu versuchen.",
  unread: "Bis dahin gelten die Standardwerte. Eine Änderung hier versucht es noch einmal.",
  less: (name) => `„${name}“ senken`,
  more: (name) => `„${name}“ erhöhen`,
  asItComes: "Standard",
  ofTemplate: (title) => `Vorlage: ${title}`,
  yours: "Von dir",
  backTo: (value) => `Zurück auf ${value}`,
  moved: (value) => `Es war ${value}. Verschoben, damit es die andere Grenze nicht kreuzt.`,
  yoursMoved: "Verschoben, damit es die andere Grenze nicht kreuzt.",
  note: "Bringt die Vorlage eine eigene Zahl mit, steht hier, welche Vorlage es ist. Deine gilt immer.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("de", buttons, { one: "Button", other: "Buttons" })})`);
    return `Verwendet von: ${all.join(", ")}.`;
  },
  unused: "Keine Vorlage verwendet es.",
};
