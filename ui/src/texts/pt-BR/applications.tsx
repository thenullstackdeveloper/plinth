import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "Aplicativos",
  listed: "Aplicativos com modelo",
  empty: "Escolha um modelo para um jogo ou aplicativo, e ele aparece quando você o usar.",
  add: "Novo aplicativo…",
  templateFor: (name) => `Modelo para ${name}`,
  choose: "Escolha um modelo…",
  chooseToAdd: "Para adicionar, escolha um modelo",
  remove: "Remover",
  removeOne: (name) => `Remover ${name}`,
  back: "Voltar",
  adding: "Adicionar um aplicativo",
  noneOpen: "Não há outro aplicativo aberto.",
  launcher: "O jogo abre por um launcher? Abra-o primeiro e escolha-o aqui, não o launcher.",
  file: "Escolher um arquivo…",
  cancel: "Cancelar",
};
