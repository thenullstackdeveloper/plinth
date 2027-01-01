import type { Texts } from "..";
import { plural } from "../plural";

export const settings: Texts["settings"] = {
  sections: "Seções",
  panel: "Painel",
  library: "Modelos",
  buttons: "Botões",
  applications: "Aplicativos",
  plugins: "Plugins",
  template: {
    title: "Modelo",
    asking: (name) => `Responda no painel: mudar para \`${name}\`?`,
    inUse: (app) => `${app} está em uso.`,
    inUseOver: (app, name) => `${app} está em uso. \`${name}\` volta quando você sair dele.`,
    missing: (name) => `\`${name}\` volta junto com o monitor.`,
    refused: (name) => `\`${name}\` não está no painel: não carrega ou não cabe.`,
  },
  map: {
    title: "Onde fica o painel",
    display: (name, size) => `${name}, ${size}`,
    mainDisplay: (name, size) => `${name}, ${size}, monitor principal`,
    main: (name) => `${name} · principal`,
    notConnected: (name) => `${name} · desconectado`,
    until: "O painel é uma janela no monitor principal até o outro voltar.",
    unfit: (name) => `Nenhum modelo cabe em ${name}. O painel é uma janela no monitor principal.`,
    fullScreenOn: (name) => `Tela cheia em ${name}`,
    fullScreenOnMain: "Tela cheia no monitor principal",
    windowOn: (name) => `Janela em ${name}`,
    windowOnMain: "Janela no monitor principal",
  },
  onScreen: { title: "Mostrar o painel neste PC", hint: "Sem ele, o Plinth continua na bandeja do sistema" },
  shownAs: { title: "Mostrar como", fullScreen: "Tela cheia", window: "Janela" },
  sidebarSide: { title: "Lado da barra lateral", left: "Esquerda", right: "Direita" },
  mouse: {
    title: "Manter o mouse fora do painel",
    hint: "Só com o painel em tela cheia, em um monitor que não seja o principal",
  },
  windows: {
    title: "Manter as janelas fora do painel",
    hint: "Com o painel em tela cheia, vão para o monitor principal",
  },
  layout: { title: "Disposição", fill: "Preencher tela", fixed: "Teclas fixas" },
  keySize: {
    title: "Tamanho da tecla",
    small: "Pequeno",
    medium: "Médio",
    large: "Grande",
    onlyFixed: "Só vale com Teclas fixas",
    byTemplate: "Este modelo define o tamanho",
    any: "O tamanho de todas as teclas",
    notLarge: "Grande não cabe aqui",
    notLargeNow: "Grande não cabe aqui. Volta quando couber",
    onlySmall: "Aqui só cabe Pequeno",
    notMediumNow: "Só cabe Pequeno. Médio volta quando couber",
    notLargeNorMediumNow: "Só cabe Pequeno. Grande volta quando couber",
    fits: (rows, cols) => {
      const row = plural("pt-BR", rows, { one: "linha", other: "linhas" });
      const key = plural("pt-BR", cols, { one: "tecla", other: "teclas" });
      return `Espaço para até ${rows} ${row} × ${cols} ${key}`;
    },
  },
  motion: {
    title: "Animações",
    always: "Sempre",
    system: "Seguir o Windows",
    reduced: "Reduzir movimento",
    alwaysHint: "Desliza e amplia mesmo se o Windows pedir menos movimento",
    systemHint: "Desliza e amplia, salvo se o Windows pedir menos movimento",
    reducedHint: "Esmaece em vez de deslizar ou ampliar",
  },
  movingPictures: {
    title: "Imagens em movimento",
    quality: "Qualidade",
    balanced: "Equilibrado",
    performance: "Desempenho",
    qualityHint: "Como foram desenhadas",
    balancedHint: "A 10 imagens por segundo, onde é possível",
    performanceHint: "Paradas",
  },
  language: {
    title: "Idioma · Language",
    system: (name) => `Do sistema (${name})`,
  },
  check: {
    title: "Verificação do modelo",
    none: "Sem problemas de contraste",
    more: (n) => `e mais ${n}`,
    languages: (names) => `Idiomas: ${names.join(", ")}`,
    missing: (name, n) =>
      `${name}: ${plural("pt-BR", n, { one: `falta ${n} texto`, other: `faltam ${n} textos` })}`,
    button: (id, text, background, ratio, needed) =>
      `${id} · ${text} sobre ${background} · ${ratio}:1 (precisa de ${needed}:1)`,
    theme: (text, background, ratio, needed) =>
      `tema · ${text} sobre ${background} · ${ratio}:1 (precisa de ${needed}:1)`,
    widget: (widget, what) => `${widget}: ${what}`,
    widgets: {
      notRead: "“widget.yaml” é um link ou não pode ser aberto",
      notYaml: "“widget.yaml” não é um YAML que o Plinth consiga ler, então nada dele é usado",
      tooLarge: "“widget.yaml” passa de 64 KB, então nada dele é usado",
      unknownVersion: "“widget.yaml” não diz “version: 1”, então nada dele é usado",
      tooMany: "só é usado o “widget.yaml” dos 16 primeiros widgets, e este vem depois",
      unknownKey: (at) => `“${at}” não tem lugar em “widget.yaml”`,
      unknownLook: (look) => `não tem o desenho “${look}”`,
      unknownPart: (look, part) => `${look} não tem “${part}”`,
      unknownSetting: (setting) => `não tem a configuração “${setting}”`,
      wrongKind: (at) => `“${at}” não está escrito como deveria`,
      outOfRange: (at) => `“${at}” tem um valor que não pode ter`,
      imageNotRead: (at) => `a imagem de “${at}” não existe ou não pode ser usada`,
      crossed: (at) => `“${at}” não fica abaixo do seu outro limite, então é usado um mais baixo`,
      missing: (button) => `o Plinth não tem este widget, e o botão “${button}” o pede`,
      contrast: (look, part, level, ratio, needed) =>
        `${look}, ${{ ok: "em repouso", warn: "no aviso", alarm: "no alarme" }[level]} · “${part}” sobre a tecla · ${ratio}:1 (precisa de ${needed}:1)`,
      overImage: (look) => `${look} tem uma imagem embaixo, então não dá para medir o contraste das suas cores`,
    },
  },
};
