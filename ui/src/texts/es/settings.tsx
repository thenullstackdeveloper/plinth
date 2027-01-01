import type { Texts } from "..";
import { plural } from "../plural";

export const settings: Texts["settings"] = {
  sections: "Secciones",
  panel: "Panel",
  library: "Plantillas",
  buttons: "Botones",
  applications: "Aplicaciones",
  plugins: "Plugins",
  template: {
    title: "Plantilla",
    asking: (name) => `Responde en el panel: ¿cambiar a \`${name}\`?`,
    inUse: (app) => `Estás usando ${app}.`,
    inUseOver: (app, name) => `Estás usando ${app}. \`${name}\` vuelve cuando salgas.`,
    missing: (name) => `\`${name}\` vuelve con su pantalla.`,
    refused: (name) => `\`${name}\` no está en el panel: no se carga o no cabe.`,
  },
  map: {
    title: "Dónde va el panel",
    display: (name, size) => `${name}, ${size}`,
    mainDisplay: (name, size) => `${name}, ${size}, pantalla principal`,
    main: (name) => `${name} · principal`,
    notConnected: (name) => `${name} · sin conectar`,
    until: "El panel es una ventana en la pantalla principal hasta que vuelva.",
    unfit: (name) => `Ninguna plantilla cabe en ${name}. El panel es una ventana en la pantalla principal.`,
    fullScreenOn: (name) => `Pantalla completa en ${name}`,
    fullScreenOnMain: "Pantalla completa en la pantalla principal",
    windowOn: (name) => `Ventana en ${name}`,
    windowOnMain: "Ventana en la pantalla principal",
  },
  onScreen: { title: "Mostrar el panel en este PC", hint: "Al quitarlo, Plinth sigue en la bandeja" },
  shownAs: { title: "Mostrar como", fullScreen: "Pantalla completa", window: "Ventana" },
  sidebarSide: { title: "Lado de la barra lateral", left: "Izquierda", right: "Derecha" },
  mouse: {
    title: "Mantener el ratón fuera del panel",
    hint: "Solo con el panel a pantalla completa, en una pantalla que no sea la principal",
  },
  windows: {
    title: "Mantener las ventanas fuera del panel",
    hint: "Con el panel a pantalla completa, van a la pantalla principal",
  },
  layout: { title: "Distribución", fill: "Llenar pantalla", fixed: "Teclas fijas" },
  keySize: {
    title: "Tamaño de tecla",
    small: "Pequeño",
    medium: "Mediano",
    large: "Grande",
    onlyFixed: "Solo se aplica con Teclas fijas",
    byTemplate: "Esta plantilla define el tamaño",
    any: "El tamaño de todas las teclas",
    notLarge: "Grande no cabe aquí",
    notLargeNow: "Grande no cabe aquí. Vuelve si cabe",
    onlySmall: "Aquí solo cabe Pequeño",
    notMediumNow: "Solo cabe Pequeño. Mediano vuelve si cabe",
    notLargeNorMediumNow: "Solo cabe Pequeño. Grande vuelve si cabe",
    fits: (rows, cols) => {
      const row = plural("es", rows, { one: "fila", other: "filas" });
      const key = plural("es", cols, { one: "tecla", other: "teclas" });
      return `Máximo: ${rows} ${row} × ${cols} ${key}`;
    },
  },
  motion: {
    title: "Animaciones",
    always: "Siempre",
    system: "Según Windows",
    reduced: "Reducir movimiento",
    alwaysHint: "Desliza y amplía aunque Windows pida menos movimiento",
    systemHint: "Desliza y amplía salvo que Windows pida menos movimiento",
    reducedHint: "Funde en vez de deslizar o ampliar",
  },
  movingPictures: {
    title: "Dibujos en movimiento",
    quality: "Calidad",
    balanced: "Equilibrado",
    performance: "Rendimiento",
    qualityHint: "Como están dibujados",
    balancedHint: "A 10 imágenes por segundo, donde se puede",
    performanceHint: "Quietos",
  },
  language: {
    title: "Idioma · Language",
    system: (name) => `El del sistema (${name})`,
  },
  check: {
    title: "Revisión de la plantilla",
    none: "Sin problemas de contraste",
    more: (n) => `y ${n} más`,
    languages: (names) => `Idiomas: ${names.join(", ")}`,
    missing: (name, n) =>
      `${name}: ${plural("es", n, { one: `falta ${n} texto`, other: `faltan ${n} textos` })}`,
    button: (id, text, background, ratio, needed) =>
      `${id} · ${text} sobre ${background} · ${ratio}:1 (necesita ${needed}:1)`,
    theme: (text, background, ratio, needed) =>
      `tema · ${text} sobre ${background} · ${ratio}:1 (necesita ${needed}:1)`,
    widget: (widget, what) => `${widget}: ${what}`,
    widgets: {
      notRead: "«widget.yaml» es un enlace o no se puede abrir",
      notYaml: "«widget.yaml» no es un YAML que Plinth pueda leer, así que no se usa nada de él",
      tooLarge: "«widget.yaml» pasa de 64 KB, así que no se usa nada de él",
      unknownVersion: "«widget.yaml» no dice «version: 1», así que no se usa nada de él",
      tooMany: "solo se usa el «widget.yaml» de los 16 primeros widgets, y este va después",
      unknownKey: (at) => `«${at}» no tiene sitio en «widget.yaml»`,
      unknownLook: (look) => `no tiene el dibujo «${look}»`,
      unknownPart: (look, part) => `${look} no tiene «${part}»`,
      unknownSetting: (setting) => `no tiene el ajuste «${setting}»`,
      wrongKind: (at) => `«${at}» no está escrito como debe`,
      outOfRange: (at) => `«${at}» tiene un valor que no puede tener`,
      imageNotRead: (at) => `la imagen de «${at}» no está o no se puede usar`,
      crossed: (at) => `«${at}» no queda por debajo de su otro límite, así que se usa uno más bajo`,
      missing: (button) => `Plinth no tiene este widget, y el botón «${button}» lo pide`,
      contrast: (look, part, level, ratio, needed) =>
        `${look}, ${{ ok: "en calma", warn: "en el aviso", alarm: "en la alarma" }[level]} · «${part}» sobre la tecla · ${ratio}:1 (necesita ${needed}:1)`,
      overImage: (look) => `${look} tiene una imagen debajo, así que no se puede medir el contraste de sus colores`,
    },
  },
};
