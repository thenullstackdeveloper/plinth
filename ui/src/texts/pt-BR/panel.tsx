import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Sair do Plinth?",
    text: "O painel fecha e para de enviar teclas.",
    cancel: "Cancelar",
    confirm: "Sair",
  },
  question: {
    title: (asked) => `Mudar para \`${asked}\`?`,
    text: (app, uses) => `${app} usa \`${uses}\`.`,
    keep: (onPanel) => `Manter \`${onPanel}\``,
    change: "Mudar",
  },
  failed: {
    press: (button) => `“${button}” não funcionou`,
    page: "A página não mudou",
    load: "O painel não carregou",
    plugin: (name) => `O Plinth desligou ${name}`,
  },
  templateError: {
    title: (name) => `\`${name}\` não carregou`,
    close: "Fechar",
  },
  noValue: "sem leitura",
  levelSaid: (level) => (level === "warn" ? "aviso" : "alarme"),
  page: "Página",
  sidebar: "Barra lateral",
  where: {
    page: (page, pages) => `Página ${page} de ${pages}`,
    pageNamed: (page, pages, name) => `Página ${page} de ${pages}: ${name}`,
    folder: (path) => `Pasta ${path}`,
    folderNamed: (path, name) => `Pasta ${path}: ${name}`,
    folderPage: (path, page, pages) => `Pasta ${path}, página ${page} de ${pages}`,
    folderPageNamed: (path, page, pages, name) => `Pasta ${path}, página ${page} de ${pages}: ${name}`,
  },
};
