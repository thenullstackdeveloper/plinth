import type { Texts } from "..";
import { plural } from "../plural";

export const plugins: Texts["plugins"] = {
  none: "O Plinth não tem nenhum plugin.",
  byPlinth: "Do Plinth",
  on: "Ligado",
  off: "Desligado",
  turnedOff: "O Plinth o desligou.",
  tryAgain: "Ligue para tentar de novo.",
  unread: "Enquanto não der para ler, isto é o padrão. Mudar algo aqui tenta de novo.",
  less: (name) => `Diminuir “${name}”`,
  more: (name) => `Aumentar “${name}”`,
  asItComes: "Padrão",
  ofTemplate: (title) => `Do modelo ${title}`,
  yours: "Seu",
  backTo: (value) => `Voltar para ${value}`,
  moved: (value) => `Era ${value}. Mudou para não cruzar com o outro limite.`,
  yoursMoved: "Mudou para não cruzar com o outro limite.",
  note: "Se o modelo traz seu próprio número, aqui aparece qual é. O seu sempre vale mais.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("pt-BR", buttons, { one: "tecla", other: "teclas" })})`);
    return `Usado por: ${all.join(", ")}.`;
  },
  unused: "Nenhum modelo o usa.",
};
