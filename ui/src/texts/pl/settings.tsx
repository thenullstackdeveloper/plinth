import type { Texts } from "..";
import { plural } from "../plural";

export const settings: Texts["settings"] = {
  sections: "Sekcje",
  panel: "Panel",
  library: "Szablony",
  buttons: "Przyciski",
  applications: "Aplikacje",
  plugins: "Wtyczki",
  template: {
    title: "Szablon",
    asking: (name) => `Odpowiedz na panelu: włączyć szablon \`${name}\`?`,
    inUse: (app) => `W użyciu: ${app}.`,
    inUseOver: (app, name) => `W użyciu: ${app}. \`${name}\` wróci po zmianie aplikacji.`,
    missing: (name) => `\`${name}\` wróci razem ze swoim ekranem.`,
    refused: (name) => `\`${name}\` nie jest na panelu: błąd lub za mało miejsca.`,
  },
  map: {
    title: "Miejsce panelu",
    display: (name, size) => `${name}, ${size}`,
    mainDisplay: (name, size) => `${name}, ${size}, ekran główny`,
    main: (name) => `${name} · główny`,
    notConnected: (name) => `${name} · niepodłączony`,
    until: "Do czasu podłączenia tego ekranu panel jest oknem na ekranie głównym.",
    unfit: (name) => `Żaden szablon nie mieści się na ekranie ${name}. Panel jest oknem na ekranie głównym.`,
    fullScreenOn: (name) => `Pełny ekran: ${name}`,
    fullScreenOnMain: "Pełny ekran na ekranie głównym",
    windowOn: (name) => `Okno: ${name}`,
    windowOnMain: "Okno na ekranie głównym",
  },
  onScreen: { title: "Pokazuj panel na tym komputerze", hint: "Bez niego Plinth działa dalej w zasobniku" },
  shownAs: { title: "Pokaż jako", fullScreen: "Pełny ekran", window: "Okno" },
  sidebarSide: { title: "Położenie paska", left: "Z lewej", right: "Z prawej" },
  mouse: {
    title: "Nie wpuszczaj myszy na panel",
    hint: "Tylko na pełnym ekranie i gdy nie jest to ekran główny",
  },
  windows: {
    title: "Nie wpuszczaj okien na panel",
    hint: "Gdy panel jest na pełnym ekranie, trafiają na ekran główny",
  },
  layout: { title: "Układ", fill: "Wypełnij ekran", fixed: "Stały rozmiar" },
  keySize: {
    title: "Rozmiar przycisków",
    small: "Mały",
    medium: "Średni",
    large: "Duży",
    onlyFixed: "Działa tylko z układem „Stały rozmiar”",
    byTemplate: "Rozmiar ustala ten szablon",
    any: "Rozmiar wszystkich przycisków",
    notLarge: "Duży się tu nie mieści",
    notLargeNow: "Duży się tu nie mieści. Wróci, gdy się zmieści",
    onlySmall: "Tu mieści się tylko Mały",
    notMediumNow: "Mieści się tylko Mały. Średni wróci, gdy się zmieści",
    notLargeNorMediumNow: "Mieści się tylko Mały. Duży wróci, gdy się zmieści",
    fits: (rows, cols) => {
      const row = plural("pl", rows, { one: "wiersz", few: "wiersze", many: "wierszy", other: "wiersza" });
      const key = plural("pl", cols, { one: "przycisk", few: "przyciski", many: "przycisków", other: "przycisku" });
      return `Maksymalnie ${rows} ${row} × ${cols} ${key}`;
    },
  },
  motion: {
    title: "Animacje",
    always: "Zawsze",
    system: "Jak w Windows",
    reduced: "Mniej ruchu",
    alwaysHint: "Przesuwanie i zoom, nawet gdy Windows prosi o mniej ruchu",
    systemHint: "Przesuwanie i zoom, chyba że Windows prosi o mniej ruchu",
    reducedHint: "Zanikanie zamiast przesuwania i zoomu",
  },
  movingPictures: {
    title: "Ruchome obrazy",
    quality: "Jakość",
    balanced: "Równowaga",
    performance: "Wydajność",
    qualityHint: "Tak, jak je narysowano",
    balancedHint: "10 klatek na sekundę, gdzie się da",
    performanceHint: "Nieruchome",
  },
  language: {
    title: "Język · Language",
    system: (name) => `Jak w systemie (${name})`,
  },
  check: {
    title: "Sprawdzanie szablonu",
    none: "Brak problemów z kontrastem",
    more: (n) => `i jeszcze ${n}`,
    languages: (names) => `Języki: ${names.join(", ")}`,
    // In the genitive, after what is missing: all but one are written alike.
    missing: (name, n) => `${name}: ${plural("pl", n, { one: `brakuje ${n} tekstu`, other: `brakuje ${n} tekstów` })}`,
    button: (id, text, background, ratio, needed) =>
      `${id} · ${text} na tle ${background} · ${ratio}:1 (wymagane ${needed}:1)`,
    theme: (text, background, ratio, needed) =>
      `motyw · ${text} na tle ${background} · ${ratio}:1 (wymagane ${needed}:1)`,
    widget: (widget, what) => `${widget}: ${what}`,
    widgets: {
      notRead: "„widget.yaml” jest dowiązaniem albo nie da się go otworzyć",
      notYaml: "„widget.yaml” nie jest plikiem YAML, który Plinth potrafi odczytać, więc nic z niego nie jest używane",
      tooLarge: "„widget.yaml” ma ponad 64 KB, więc nic z niego nie jest używane",
      unknownVersion: "w „widget.yaml” nie ma „version: 1”, więc nic z niego nie jest używane",
      tooMany: "używany jest tylko „widget.yaml” pierwszych 16 widgetów, a ten jest dalej",
      unknownKey: (at) => `„${at}” nie pasuje do „widget.yaml”`,
      unknownLook: (look) => `nie ma rysunku „${look}”`,
      unknownPart: (look, part) => `${look} nie ma „${part}”`,
      unknownSetting: (setting) => `nie ma ustawienia „${setting}”`,
      wrongKind: (at) => `„${at}” nie jest zapisane tak, jak trzeba`,
      outOfRange: (at) => `„${at}” ma wartość, której mieć nie może`,
      imageNotRead: (at) => `obrazu dla „${at}” nie ma albo nie da się go użyć`,
      crossed: (at) => `„${at}” nie jest poniżej swojego drugiego progu, więc używany jest niższy`,
      missing: (button) => `Plinth nie ma tego widgetu, a prosi o niego przycisk „${button}”`,
      contrast: (look, part, level, ratio, needed) =>
        `${look}, ${{ ok: "w spoczynku", warn: "przy ostrzeżeniu", alarm: "w stanie alarmowym" }[level]} · „${part}” na tle klawisza · ${ratio}:1 (wymagane ${needed}:1)`,
      overImage: (look) => `pod ${look} jest obraz, więc nie da się zmierzyć kontrastu jego kolorów`,
    },
  },
};
