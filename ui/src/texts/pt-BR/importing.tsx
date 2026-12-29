import type { Texts } from "..";
import { plural } from "../plural";

export const importing: Texts["importing"] = {
  title: "Importar perfil do Stream Deck",
  becomes: (profile, template, pages, buttons) => (
    <>
      {profile} vira o modelo {template}, com{" "}
      {plural("pt-BR", pages, { one: `${pages} página`, other: `${pages} páginas` })} e{" "}
      {plural("pt-BR", buttons, { one: `${buttons} botão`, other: `${buttons} botões` })}.
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} não tem nada que o Plinth possa importar, por isso nenhum modelo será criado. Salve o relatório para
      ter a lista de tudo o que ficou de fora, com o motivo.
    </>
  ),
  everything: "Tudo o que há no perfil será importado.",
  shortcuts: "Os atalhos são importados como o perfil os envia: um aplicativo em outro idioma pode usar outras teclas.",
  lost: "Ficou de fora",
  changed: "Mudou",
  contrast: "Contraste",
  untitled: "Sem título",
  cell: (page, row, col) => `${page}, linha ${row}, coluna ${col}`,
  launchers: {
    title: "Programas e links",
    hint: "Os botões do modelo abrem estes itens. Importar adiciona todos ao seu launchers.json e mostra só os que você marcar.",
    warning: "Abre algo fora do Plinth",
  },
  importedHere: (path) => <>Importado para {path}. Está em Meus modelos, no menu da bandeja do sistema.</>,
  importedElsewhere: (path) => (
    <>
      Importado para {path}. Para escolhê-lo na bandeja do sistema, mova-o para Meus modelos (Abrir a pasta de modelos).
    </>
  ),
  saved: (path) => <>Salvo em {path}.</>,
  cancel: "Cancelar",
  accept: "Importar",
  saveReport: "Salvar relatório…",
  close: "Fechar",
};
