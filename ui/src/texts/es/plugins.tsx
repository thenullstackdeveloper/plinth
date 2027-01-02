import type { Texts } from "..";
import { plural } from "../plural";

export const plugins: Texts["plugins"] = {
  none: "Plinth no tiene ningún plugin.",
  byPlinth: "De Plinth",
  on: "Encendido",
  off: "Apagado",
  turnedOff: "Plinth lo ha apagado.",
  tryAgain: "Enciéndelo para probar otra vez.",
  unread: "Mientras no se pueda leer, esto es lo de serie. Al cambiar algo aquí se intenta otra vez.",
  less: (name) => `Bajar «${name}»`,
  more: (name) => `Subir «${name}»`,
  asItComes: "De serie",
  ofTemplate: (title) => `De ${title}`,
  yours: "Tuyo",
  backTo: (value) => `Volver a ${value}`,
  moved: (value) => `Era ${value}. Se ha movido para no cruzarse con el otro límite.`,
  yoursMoved: "Se ha movido para no cruzarse con el otro límite.",
  note: "Si la plantilla trae su número, aquí pone de cuál es. Lo tuyo gana siempre.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("es", buttons, { one: "tecla", other: "teclas" })})`);
    return `Lo usan: ${all.join(", ")}.`;
  },
  unused: "Ninguna plantilla lo usa.",
};
