import type { Texts } from "..";
import { plural } from "../plural";

export const plugins: Texts["plugins"] = {
  none: "Plinth nie ma żadnych wtyczek.",
  byPlinth: "Od Plinth",
  on: "Włączone",
  off: "Wyłączone",
  turnedOff: "Wyłączone przez Plinth.",
  tryAgain: "Włącz, aby spróbować ponownie.",
  unread: "Do tego czasu obowiązują wartości domyślne. Zmień coś tutaj, aby spróbować ponownie.",
  less: (name) => `Zmniejsz „${name}”`,
  more: (name) => `Zwiększ „${name}”`,
  asItComes: "Domyślnie",
  ofTemplate: (title) => `Szablon: ${title}`,
  yours: "Twoje",
  backTo: (value) => `Wróć do ${value}`,
  moved: (value) => `Było ${value}. Przesunięto, aby nie minąć drugiej granicy.`,
  yoursMoved: "Przesunięto, aby nie minąć drugiej granicy.",
  note: "Jeśli szablon ma własną liczbę, tutaj widać, który to szablon. Twoja zawsze ma pierwszeństwo.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("pl", buttons, { one: "przycisk", few: "przyciski", many: "przycisków", other: "przycisku" })})`);
    return `Używane w: ${all.join(", ")}.`;
  },
  unused: "Żaden szablon tego nie używa.",
};
