import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Quitter Plinth ?",
    text: "Le panneau se ferme et n’envoie plus de touches.",
    cancel: "Annuler",
    confirm: "Quitter",
  },
  question: {
    title: (asked) => `Passer à \`${asked}\` ?`,
    text: (app, uses) => `${app} utilise \`${uses}\`.`,
    keep: (onPanel) => `Garder \`${onPanel}\``,
    change: "Changer",
  },
  failed: {
    press: (button) => `« ${button} » a échoué`,
    page: "La page n’a pas changé",
    load: "Panneau non chargé",
    plugin: (name) => `Plinth a désactivé ${name}`,
  },
  templateError: {
    title: (name) => `\`${name}\` non chargé`,
    close: "Fermer",
  },
  noValue: "aucune donnée",
  levelSaid: (level) => (level === "warn" ? "avertissement" : "alarme"),
  page: "Page",
  sidebar: "Barre latérale",
  where: {
    page: (page, pages) => `Page ${page} sur ${pages}`,
    pageNamed: (page, pages, name) => `Page ${page} sur ${pages} : ${name}`,
    folder: (path) => `Dossier ${path}`,
    folderNamed: (path, name) => `Dossier ${path} : ${name}`,
    folderPage: (path, page, pages) => `Dossier ${path}, page ${page} sur ${pages}`,
    folderPageNamed: (path, page, pages, name) => `Dossier ${path}, page ${page} sur ${pages} : ${name}`,
  },
};
