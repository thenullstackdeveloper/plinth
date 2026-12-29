import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "Intégrés",
  myTemplates: "Mes modèles",
  none: "(aucun)",
  invalid: (name) => `${name} (non valide)`,
  locked: "Panneau verrouillé : déverrouillez-le pour changer de modèle",
  importProfile: "Importer un profil Stream Deck…",
  reloadTemplates: "Recharger les modèles",
  openTemplatesFolder: "Ouvrir le dossier des modèles",
};
