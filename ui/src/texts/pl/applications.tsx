import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "Aplikacje",
  listed: "Aplikacje z szablonem",
  empty: "Wybierz szablon dla gry lub aplikacji, a pojawi się, gdy będziesz jej używać.",
  add: "Dodaj aplikację…",
  templateFor: (name) => `Szablon dla: ${name}`,
  choose: "Wybierz szablon…",
  chooseToAdd: "Wybierz szablon, aby dodać aplikację",
  remove: "Usuń",
  removeOne: (name) => `Usuń: ${name}`,
  back: "Wstecz",
  adding: "Dodawanie aplikacji",
  noneOpen: "Brak innych otwartych aplikacji.",
  launcher: "Uruchamiasz grę przez launcher? Najpierw ją otwórz i wybierz tutaj, a nie launcher.",
  file: "Wybierz plik…",
  cancel: "Anuluj",
};
