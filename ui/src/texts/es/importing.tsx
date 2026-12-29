import type { Texts } from "..";
import { plural } from "../plural";

export const importing: Texts["importing"] = {
  title: "Importar perfil de Stream Deck",
  becomes: (profile, template, pages, buttons) => (
    <>
      {profile} se convierte en la plantilla {template}, con{" "}
      {plural("es", pages, { one: `${pages} página`, other: `${pages} páginas` })} y{" "}
      {plural("es", buttons, { one: `${buttons} botón`, other: `${buttons} botones` })}.
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} no tiene nada que Plinth pueda importar, así que no crea ninguna plantilla. Guarda su informe para
      conservar todo lo que se queda fuera, con el motivo.
    </>
  ),
  everything: "Todo lo que hay en el perfil se importa.",
  shortcuts: "Los atajos se importan como los envía el perfil: una aplicación en otro idioma puede usar otras teclas.",
  lost: "Se queda fuera",
  changed: "Ha cambiado",
  contrast: "Contraste",
  untitled: "Sin título",
  cell: (page, row, col) => `${page}, fila ${row}, columna ${col}`,
  launchers: {
    title: "Programas y enlaces",
    hint: "Los botones de la plantilla abren esto. Importar lo añade todo a tu launchers.json y solo muestra lo que marques.",
    warning: "Abre algo fuera de Plinth",
  },
  importedHere: (path) => <>Importada en {path}. Está en Mis plantillas, en el menú de la bandeja.</>,
  importedElsewhere: (path) => (
    <>
      Importada en {path}. Para elegirla en la bandeja, muévela a Mis plantillas (Abrir la carpeta de plantillas).
    </>
  ),
  saved: (path) => <>Guardado en {path}.</>,
  cancel: "Cancelar",
  accept: "Importar",
  saveReport: "Guardar informe…",
  close: "Cerrar",
};
