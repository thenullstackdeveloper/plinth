import type { Texts } from "..";
import { plural } from "../plural";

export const settings: Texts["settings"] = {
  sections: "Bereiche",
  panel: "Panel",
  library: "Vorlagen",
  buttons: "Buttons",
  applications: "Apps",
  template: {
    title: "Vorlage",
    asking: (name) => `Antworte auf dem Panel: zu \`${name}\` wechseln?`,
    inUse: (app) => `${app} ist aktiv.`,
    inUseOver: (app, name) => `${app} ist aktiv. Danach kommt \`${name}\` zurück.`,
    missing: (name) => `\`${name}\` kommt mit dem Bildschirm zurück.`,
    refused: (name) => `\`${name}\` fehlt auf dem Panel: lädt nicht oder passt nicht.`,
  },
  map: {
    title: "Wo das Panel erscheint",
    display: (name, size) => `${name}, ${size}`,
    mainDisplay: (name, size) => `${name}, ${size}, Hauptbildschirm`,
    main: (name) => `${name} · primär`,
    notConnected: (name) => `${name} · getrennt`,
    until: "Solange er fehlt, ist das Panel ein Fenster auf dem Hauptbildschirm.",
    unfit: (name) => `Keine Vorlage passt auf ${name}. Das Panel ist ein Fenster auf dem Hauptbildschirm.`,
    fullScreenOn: (name) => `Vollbild auf ${name}`,
    fullScreenOnMain: "Vollbild auf dem Hauptbildschirm",
    windowOn: (name) => `Fenster auf ${name}`,
    windowOnMain: "Fenster auf dem Hauptbildschirm",
  },
  onScreen: { title: "Panel auf diesem PC zeigen", hint: "Sonst läuft Plinth im Infobereich weiter" },
  shownAs: { title: "Anzeigen als", fullScreen: "Vollbild", window: "Fenster" },
  sidebarSide: { title: "Seitenleiste", left: "Links", right: "Rechts" },
  mouse: {
    title: "Maus vom Panel fernhalten",
    hint: "Nur bei Vollbild, nicht auf dem Hauptbildschirm",
  },
  windows: {
    title: "Fenster vom Panel fernhalten",
    hint: "Bei Vollbild kommen sie auf den Hauptbildschirm",
  },
  layout: { title: "Anordnung", fill: "Ausfüllen", fixed: "Feste Größe" },
  keySize: {
    title: "Button-Größe",
    small: "Klein",
    medium: "Mittel",
    large: "Groß",
    onlyFixed: "Gilt nur bei „Feste Größe“",
    byTemplate: "Diese Vorlage bestimmt die Größe",
    any: "Die Größe aller Buttons",
    notLarge: "„Groß“ passt hier nicht",
    notLargeNow: "„Groß“ passt hier nicht. Es gilt, wo es passt",
    onlySmall: "Hier passt nur „Klein“",
    notMediumNow: "Hier passt nur „Klein“. „Mittel“ gilt, wo es passt",
    notLargeNorMediumNow: "Hier passt nur „Klein“. „Groß“ gilt, wo es passt",
    fits: (rows, cols) => {
      const row = plural("de", rows, { one: "Zeile", other: "Zeilen" });
      const key = plural("de", cols, { one: "Button", other: "Buttons" });
      return `Platz für bis zu ${rows} ${row} × ${cols} ${key}`;
    },
  },
  motion: {
    title: "Animationen",
    always: "Immer",
    system: "Wie Windows",
    reduced: "Reduziert",
    alwaysHint: "Gleiten und Zoomen, egal, was Windows vorgibt",
    systemHint: "Gleiten und Zoomen, außer Windows will weniger Bewegung",
    reducedHint: "Überblenden statt Gleiten und Zoomen",
  },
  movingPictures: {
    title: "Bewegte Bilder",
    quality: "Qualität",
    balanced: "Ausgewogen",
    performance: "Leistung",
    qualityHint: "Wie gezeichnet",
    balancedHint: "10 Bilder pro Sekunde, wo es geht",
    performanceHint: "Sie stehen still",
  },
  language: {
    title: "Sprache · Language",
    system: (name) => `Systemstandard (${name})`,
  },
  check: {
    title: "Vorlagenprüfung",
    none: "Keine Kontrastprobleme",
    languages: (names) => `Sprachen: ${names.join(", ")}`,
    missing: (name, n) => `${name}: ${plural("de", n, { one: `${n} Text fehlt`, other: `${n} Texte fehlen` })}`,
    button: (id, text, background, ratio, needed) =>
      `${id} · ${text} auf ${background} · ${ratio}:1 (nötig: ${needed}:1)`,
    theme: (text, background, ratio, needed) =>
      `Design · ${text} auf ${background} · ${ratio}:1 (nötig: ${needed}:1)`,
    widget: (widget, what) => `${widget}: ${what}`,
    widgets: {
      notRead: "„widget.yaml“ ist ein Link oder lässt sich nicht öffnen",
      notYaml: "„widget.yaml“ ist kein YAML, das Plinth lesen kann, und wird nicht verwendet",
      tooLarge: "„widget.yaml“ ist größer als 64 KB und wird nicht verwendet",
      unknownVersion: "in „widget.yaml“ steht nicht „version: 1“, daher wird sie nicht verwendet",
      tooMany: "nur die „widget.yaml“ der ersten 16 Widgets wird verwendet, und dieses kommt danach",
      unknownKey: (at) => `„${at}“ gehört nicht in „widget.yaml“`,
      unknownLook: (look) => `die Darstellung „${look}“ gibt es nicht`,
      unknownPart: (look, part) => `${look} hat kein „${part}“`,
      unknownSetting: (setting) => `die Einstellung „${setting}“ gibt es nicht`,
      wrongKind: (at) => `„${at}“ ist nicht richtig geschrieben`,
      outOfRange: (at) => `„${at}“ hat einen Wert, der nicht möglich ist`,
      imageNotRead: (at) => `das Bild von „${at}“ fehlt oder lässt sich nicht verwenden`,
      crossed: (at) => `„${at}“ liegt nicht unter dem anderen Grenzwert, daher gilt ein niedrigerer`,
      missing: (button) => `Plinth hat dieses Widget nicht, und der Button „${button}“ verlangt es`,
      contrast: (look, part, level, ratio, needed) =>
        `${look}, ${{ ok: "in Ruhe", warn: "bei der Warnung", alarm: "beim Alarm" }[level]} · „${part}“ auf der Taste · ${ratio}:1 (nötig: ${needed}:1)`,
      overImage: (look) => `unter ${look} liegt ein Bild, daher lässt sich der Kontrast der Farben nicht messen`,
    },
  },
};
