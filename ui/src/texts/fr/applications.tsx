import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "Applications",
  listed: "Applications avec un modèle",
  empty: "Choisissez un modèle pour un jeu ou une application : il s’affiche quand vous l’utilisez.",
  add: "Ajouter une application…",
  templateFor: (name) => `Modèle pour ${name}`,
  choose: "Choisir un modèle…",
  chooseToAdd: "Pour l’ajouter, choisissez un modèle",
  remove: "Retirer",
  removeOne: (name) => `Retirer ${name}`,
  back: "Retour",
  adding: "Ajouter une application",
  noneOpen: "Aucune autre application ouverte.",
  launcher: "Le jeu passe par un lanceur ? Ouvrez d’abord le jeu et choisissez-le ici, pas le lanceur.",
  file: "Choisir un fichier…",
  cancel: "Annuler",
};
