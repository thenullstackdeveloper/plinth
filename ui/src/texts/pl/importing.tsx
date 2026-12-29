import type { Texts } from "..";
import { plural } from "../plural";

export const importing: Texts["importing"] = {
  title: "Importuj profil Stream Deck",
  becomes: (profile, template, pages, buttons) => (
    <>
      Z profilu {profile} powstanie szablon {template}:{" "}
      {plural("pl", pages, {
        one: `${pages} strona`,
        few: `${pages} strony`,
        many: `${pages} stron`,
        other: `${pages} strony`,
      })}{" "}
      i{" "}
      {plural("pl", buttons, {
        one: `${buttons} przycisk`,
        few: `${buttons} przyciski`,
        many: `${buttons} przycisków`,
        other: `${buttons} przycisku`,
      })}
      .
    </>
  ),
  nothing: (profile) => (
    <>
      Profil {profile} nie zawiera nic, co Plinth mógłby zaimportować, więc szablon nie powstanie. Zapisz raport, aby
      zachować listę pominiętych rzeczy wraz z powodami.
    </>
  ),
  everything: "Wszystko z profilu zostanie zaimportowane.",
  shortcuts: "Skróty są importowane tak, jak wysyła je profil: aplikacja w innym języku może używać innych klawiszy.",
  lost: "Pominięte",
  changed: "Zmienione",
  contrast: "Kontrast",
  untitled: "Bez tytułu",
  cell: (page, row, col) => `${page}, wiersz ${row}, kolumna ${col}`,
  launchers: {
    title: "Programy i linki",
    hint: "Otwierają je przyciski szablonu. „Importuj” doda wszystkie do Twojego launchers.json, ale widoczne będą tylko zaznaczone.",
    warning: "Otwiera coś poza Plinth",
  },
  importedHere: (path) => <>Zaimportowano do {path}. Szablon jest w „Moje szablony”, w menu zasobnika.</>,
  importedElsewhere: (path) => (
    <>
      Zaimportowano do {path}. Aby wybrać szablon w zasobniku, przenieś go do „Moje szablony” („Otwórz folder szablonów”).
    </>
  ),
  saved: (path) => <>Zapisano w {path}.</>,
  cancel: "Anuluj",
  accept: "Importuj",
  saveReport: "Zapisz raport…",
  close: "Zamknij",
};
