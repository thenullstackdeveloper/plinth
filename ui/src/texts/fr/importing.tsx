import type { Texts } from "..";
import { plural } from "../plural";

export const importing: Texts["importing"] = {
  title: "Importer un profil Stream Deck",
  becomes: (profile, template, pages, buttons) => (
    <>
      {profile} devient le modèle {template}, avec{" "}
      {plural("fr", pages, { one: `${pages} page`, other: `${pages} pages` })} et{" "}
      {plural("fr", buttons, { one: `${buttons} bouton`, other: `${buttons} boutons` })}.
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} ne contient rien que Plinth puisse importer : aucun modèle n’est créé. Enregistrez son rapport pour
      garder la liste de ce qui n’est pas importé, avec la raison.
    </>
  ),
  everything: "Tout le contenu du profil est importé.",
  shortcuts:
    "Les raccourcis sont importés tels quels : une application dans une autre langue peut en utiliser d’autres.",
  lost: "Non importé",
  changed: "Modifié",
  contrast: "Contraste",
  untitled: "Sans titre",
  cell: (page, row, col) => `${page}, ligne ${row}, colonne ${col}`,
  launchers: {
    title: "Lanceurs",
    hint: "Des boutons du modèle les ouvrent. « Importer » les ajoute tous à votre launchers.json et n’affiche que ceux que vous cochez.",
    warning: "Ouvre quelque chose hors de Plinth",
  },
  importedHere: (path) => <>Importé dans {path}. Il est dans « Mes modèles » (zone de notification).</>,
  importedElsewhere: (path) => (
    <>
      Importé dans {path}. Pour le choisir dans la zone de notification, mettez-le dans « Mes modèles » (« Ouvrir le dossier des modèles »).
    </>
  ),
  saved: (path) => <>Enregistré : {path}.</>,
  cancel: "Annuler",
  accept: "Importer",
  saveReport: "Enregistrer le rapport…",
  close: "Fermer",
};
