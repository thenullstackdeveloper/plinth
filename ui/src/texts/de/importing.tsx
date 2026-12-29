import type { Texts } from "..";
import { plural } from "../plural";

export const importing: Texts["importing"] = {
  title: "Stream Deck-Profil importieren",
  becomes: (profile, template, pages, buttons) => (
    <>
      Aus {profile} wird die Vorlage {template} mit{" "}
      {plural("de", pages, { one: `${pages} Seite`, other: `${pages} Seiten` })} und{" "}
      {plural("de", buttons, { one: `${buttons} Button`, other: `${buttons} Buttons` })}.
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} enthält nichts, was Plinth importieren kann, daher entsteht keine Vorlage. Speichere den Bericht, um
      alles Weggelassene samt Grund festzuhalten.
    </>
  ),
  everything: "Das Profil wird vollständig importiert.",
  shortcuts: "Tastenkürzel kommen unverändert aus dem Profil: Eine App in einer anderen Sprache kann andere nutzen.",
  lost: "Weggelassen",
  changed: "Geändert",
  contrast: "Kontrast",
  untitled: "Ohne Titel",
  cell: (page, row, col) => `${page}, Zeile ${row}, Spalte ${col}`,
  launchers: {
    title: "Verknüpfungen",
    hint: "Buttons der Vorlage öffnen sie. „Importieren“ fügt alle zu deiner launchers.json hinzu und zeigt nur die angehakten.",
    warning: "Öffnet etwas außerhalb von Plinth",
  },
  importedHere: (path) => <>Vorlage importiert: {path}. Sie ist im Infobereich unter „Meine Vorlagen“.</>,
  importedElsewhere: (path) => (
    <>
      Vorlage importiert: {path}. Zum Wählen im Infobereich verschiebe sie zu „Meine Vorlagen“ („Vorlagenordner
      öffnen“).
    </>
  ),
  saved: (path) => <>Gespeichert: {path}.</>,
  cancel: "Abbrechen",
  accept: "Importieren",
  saveReport: "Bericht speichern…",
  close: "Schließen",
};
