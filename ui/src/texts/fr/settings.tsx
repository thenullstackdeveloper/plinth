import type { Texts } from "..";
import { plural } from "../plural";

export const settings: Texts["settings"] = {
  sections: "Sections",
  panel: "Panneau",
  library: "Modèles",
  buttons: "Boutons",
  applications: "Applications",
  template: {
    title: "Modèle",
    asking: (name) => `Répondez sur le panneau : passer à \`${name}\` ?`,
    inUse: (app) => `Vous utilisez ${app}.`,
    inUseOver: (app, name) => `Vous utilisez ${app}. \`${name}\` reviendra ensuite.`,
    missing: (name) => `\`${name}\` reviendra avec son écran.`,
    refused: (name) => `\`${name}\` n’est pas affiché : non chargé ou trop grand.`,
  },
  map: {
    title: "Emplacement du panneau",
    display: (name, size) => `${name}, ${size}`,
    mainDisplay: (name, size) => `${name}, ${size}, écran principal`,
    main: (name) => `${name} · principal`,
    notConnected: (name) => `${name} · non connecté`,
    until: "En attendant cet écran, le panneau est une fenêtre sur l’écran principal.",
    unfit: (name) => `Aucun modèle ne tient sur ${name}. Le panneau est une fenêtre sur l’écran principal.`,
    fullScreenOn: (name) => `Plein écran sur ${name}`,
    fullScreenOnMain: "Plein écran sur l’écran principal",
    windowOn: (name) => `Fenêtre sur ${name}`,
    windowOnMain: "Fenêtre sur l’écran principal",
  },
  onScreen: { title: "Afficher le panneau sur ce PC", hint: "Masqué, Plinth reste dans la zone de notification" },
  shownAs: { title: "Affichage", fullScreen: "Plein écran", window: "Fenêtre" },
  sidebarSide: { title: "Côté de la barre latérale", left: "Gauche", right: "Droite" },
  mouse: {
    title: "Garder la souris hors du panneau",
    hint: "Seulement si le panneau est en plein écran, sur un écran autre que le principal",
  },
  windows: {
    title: "Garder les fenêtres hors du panneau",
    hint: "Panneau en plein écran : elles vont sur l’écran principal",
  },
  layout: { title: "Disposition", fill: "Remplir l’écran", fixed: "Touches fixes" },
  keySize: {
    title: "Taille de touche",
    small: "Petite",
    medium: "Moyenne",
    large: "Grande",
    onlyFixed: "Seulement avec « Touches fixes »",
    byTemplate: "Ce modèle impose sa propre taille",
    any: "La taille de toutes les touches",
    notLarge: "Grande ne tient pas ici",
    notLargeNow: "Grande ne tient pas ici. Reviendra si possible",
    onlySmall: "Seule Petite tient ici",
    notMediumNow: "Seule Petite tient. Moyenne si possible",
    notLargeNorMediumNow: "Seule Petite tient. Grande si possible",
    fits: (rows, cols) => {
      const row = plural("fr", rows, { one: "ligne", other: "lignes" });
      const key = plural("fr", cols, { one: "touche", other: "touches" });
      return `Place pour ${rows} ${row} × ${cols} ${key} au plus`;
    },
  },
  motion: {
    title: "Animations",
    always: "Toujours",
    system: "Selon Windows",
    reduced: "Réduites",
    alwaysHint: "Glissements et zooms, même si Windows demande de les réduire",
    systemHint: "Glissements et zooms, sauf si Windows demande de les réduire",
    reducedHint: "Fondus au lieu de glissements et zooms",
  },
  movingPictures: {
    title: "Images animées",
    quality: "Qualité",
    balanced: "Équilibré",
    performance: "Performances",
    qualityHint: "Telles qu’elles sont dessinées",
    balancedHint: "10 images par seconde, si possible",
    performanceHint: "Immobiles",
  },
  language: {
    title: "Langue · Language",
    system: (name) => `Langue du système (${name})`,
  },
  check: {
    title: "Vérification du modèle",
    none: "Aucun problème de contraste",
    languages: (names) => `Langues : ${names.join(", ")}`,
    missing: (name, n) =>
      `${name} : ${plural("fr", n, { one: `${n} texte absent`, other: `${n} textes absents` })}`,
    button: (id, text, background, ratio, needed) =>
      `${id} · ${text} sur ${background} · ${ratio}:1 (il faut ${needed}:1)`,
    theme: (text, background, ratio, needed) =>
      `thème · ${text} sur ${background} · ${ratio}:1 (il faut ${needed}:1)`,
  },
};
