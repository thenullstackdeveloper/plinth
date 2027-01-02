import type { Texts } from "..";
import { plural } from "../plural";

export const plugins: Texts["plugins"] = {
  none: "Plinth n’a aucun plugin.",
  byPlinth: "De Plinth",
  on: "Activé",
  off: "Désactivé",
  turnedOff: "Plinth l’a désactivé.",
  tryAgain: "Activez-le pour réessayer.",
  unread: "En attendant, voici les valeurs par défaut. Modifiez quelque chose ici pour réessayer.",
  less: (name) => `Baisser « ${name} »`,
  more: (name) => `Augmenter « ${name} »`,
  asItComes: "Par défaut",
  ofTemplate: (title) => `Modèle : ${title}`,
  yours: "Votre choix",
  backTo: (value) => `Revenir à ${value}`,
  moved: (value) => `C’était ${value}. Déplacé pour ne pas croiser l’autre limite.`,
  yoursMoved: "Déplacé pour ne pas croiser l’autre limite.",
  note: "Si le modèle apporte son propre nombre, son nom est indiqué ici. Le vôtre l’emporte toujours.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("fr", buttons, { one: "touche", other: "touches" })})`);
    return `Utilisé par : ${all.join(", ")}.`;
  },
  unused: "Aucun modèle ne l’utilise.",
};
