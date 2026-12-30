import type { UiLanguage } from "../src/texts/languages";

/**
 * The look of a button in its worst case, as HTML with the heights it will have, to measure whether it fits in
 * the card before it is built. It goes away once the look has everything in it and is measured itself.
 */
type RoomTexts = {
  look: string;
  /** What its tab says under its name, at its longest. */
  ofTemplate: string;
  state: string;
  states: [off: string, on: string];
  icon: string;
  image: string;
  name: string;
  size: string;
  high: string;
  wide: string;
  tone: string;
  colours: string;
  choose: string;
  removeIcon: string;
  removeImage: string;
  showName: string;
  changed: string;
  backToTone: string;
  /** Background, when touched, letters, icon, border, halo, shadow and disc. */
  eight: [string, string, string, string, string, string, string, string];
  /** The name, the second text, the icon and the border, with the contrast there is and the one it takes. */
  bad: ((now: string, least: string) => string)[];
};

const TEXTS: Record<UiLanguage, RoomTexts> = {
  en: {
    look: "Look",
    ofTemplate: "The template’s",
    state: "State",
    states: ["Off", "On"],
    icon: "Icon",
    image: "Image",
    name: "Name",
    size: "Size",
    high: "Height",
    wide: "Width",
    tone: "Tone",
    colours: "Colours",
    choose: "Choose…",
    removeIcon: "Remove the icon",
    removeImage: "Remove the image",
    showName: "Show it on the button",
    changed: "A dot marks those you changed",
    backToTone: "Back to the tone’s",
    eight: ["Background", "Touched", "Text", "Icon", "Border", "Halo", "Shadow", "Disc"],
    bad: [
      (now, least) => `The name is hard to read: a contrast of ${now}, and it takes ${least}.`,
      (now, least) => `The second text is hard to read: a contrast of ${now}, and it takes ${least}.`,
      (now, least) => `The icon is hard to see: a contrast of ${now}, and it takes ${least}.`,
      (now, least) => `The border is hard to see on the panel: a contrast of ${now}, and it takes ${least}.`,
    ],
  },
  de: {
    look: "Aussehen",
    ofTemplate: "Wie in der Vorlage",
    state: "Zustand",
    states: ["Aus", "An"],
    icon: "Symbol",
    image: "Bild",
    name: "Name",
    size: "Größe",
    high: "Höhe",
    wide: "Breite",
    tone: "Farbton",
    colours: "Farben",
    choose: "Auswählen…",
    removeIcon: "Symbol entfernen",
    removeImage: "Bild entfernen",
    showName: "Auf dem Button anzeigen",
    changed: "Mit Punkt: von dir geändert",
    backToTone: "Zurück zum Farbton",
    eight: ["Fläche", "Berührt", "Schrift", "Symbol", "Rahmen", "Schein", "Schatten", "Scheibe"],
    bad: [
      (now, least) => `Der Name ist schlecht lesbar: Kontrast ${now}, nötig sind ${least}.`,
      (now, least) => `Der zweite Text ist schlecht lesbar: Kontrast ${now}, nötig sind ${least}.`,
      (now, least) => `Das Symbol ist schlecht zu sehen: Kontrast ${now}, nötig sind ${least}.`,
      (now, least) => `Der Rahmen ist auf dem Panel kaum zu sehen: Kontrast ${now}, nötig sind ${least}.`,
    ],
  },
  es: {
    look: "Aspecto",
    ofTemplate: "El de la plantilla",
    state: "Estado",
    states: ["Apagado", "Encendido"],
    icon: "Icono",
    image: "Imagen",
    name: "Nombre",
    size: "Tamaño",
    high: "Alto",
    wide: "Ancho",
    tone: "Tono",
    colours: "Colores",
    choose: "Elegir…",
    removeIcon: "Quitar el icono",
    removeImage: "Quitar la imagen",
    showName: "Enseñarlo en el botón",
    changed: "Con punto, los que has cambiado",
    backToTone: "Volver a los del tono",
    eight: ["Fondo", "Al tocar", "Letra", "Icono", "Borde", "Halo", "Sombra", "Disco"],
    bad: [
      (now, least) => `El nombre se lee mal: ${now} de contraste, y hace falta ${least}.`,
      (now, least) => `El segundo texto se lee mal: ${now} de contraste, y hace falta ${least}.`,
      (now, least) => `El icono se ve mal: ${now} de contraste, y hace falta ${least}.`,
      (now, least) => `El borde casi no se ve sobre el panel: ${now} de contraste, y hace falta ${least}.`,
    ],
  },
  fr: {
    look: "Aspect",
    ofTemplate: "Celui du modèle",
    state: "État",
    states: ["Désactivé", "Activé"],
    icon: "Icône",
    image: "Image",
    name: "Nom",
    size: "Taille",
    high: "Hauteur",
    wide: "Largeur",
    tone: "Ton",
    colours: "Couleurs",
    choose: "Choisir…",
    removeIcon: "Retirer l’icône",
    removeImage: "Retirer l’image",
    showName: "L’afficher sur le bouton",
    changed: "Un point marque vos couleurs",
    backToTone: "Revenir à celles du ton",
    eight: ["Fond", "Au toucher", "Texte", "Icône", "Bordure", "Halo", "Ombre", "Disque"],
    bad: [
      (now, least) => `Le nom se lit mal : contraste de ${now}, il faut ${least}.`,
      (now, least) => `Le second texte se lit mal : contraste de ${now}, il faut ${least}.`,
      (now, least) => `L’icône se voit mal : contraste de ${now}, il faut ${least}.`,
      (now, least) => `La bordure se voit à peine sur le panneau : contraste de ${now}, il faut ${least}.`,
    ],
  },
  "pt-BR": {
    look: "Aparência",
    ofTemplate: "A do modelo",
    state: "Estado",
    states: ["Desligado", "Ligado"],
    icon: "Ícone",
    image: "Imagem",
    name: "Nome",
    size: "Tamanho",
    high: "Altura",
    wide: "Largura",
    tone: "Tom",
    colours: "Cores",
    choose: "Escolher…",
    removeIcon: "Remover o ícone",
    removeImage: "Remover a imagem",
    showName: "Mostrar no botão",
    changed: "Com ponto, as que você mudou",
    backToTone: "Voltar às do tom",
    eight: ["Fundo", "Ao tocar", "Texto", "Ícone", "Borda", "Halo", "Sombra", "Disco"],
    bad: [
      (now, least) => `O nome está difícil de ler: contraste de ${now}, e precisa de ${least}.`,
      (now, least) => `O segundo texto está difícil de ler: contraste de ${now}, e precisa de ${least}.`,
      (now, least) => `O ícone está difícil de ver: contraste de ${now}, e precisa de ${least}.`,
      (now, least) => `A borda quase não aparece no painel: contraste de ${now}, e precisa de ${least}.`,
    ],
  },
  pl: {
    look: "Wygląd",
    ofTemplate: "Jak w szablonie",
    state: "Stan",
    states: ["Wyłączone", "Włączone"],
    icon: "Ikona",
    image: "Obraz",
    name: "Nazwa",
    size: "Rozmiar",
    high: "Wysokość",
    wide: "Szerokość",
    tone: "Ton",
    colours: "Kolory",
    choose: "Wybierz…",
    removeIcon: "Usuń ikonę",
    removeImage: "Usuń obraz",
    showName: "Pokaż na przycisku",
    changed: "Kropka oznacza zmienione",
    backToTone: "Wróć do kolorów tonu",
    eight: ["Tło", "Po dotknięciu", "Tekst", "Ikona", "Ramka", "Poświata", "Cień", "Krążek"],
    bad: [
      (now, least) => `Nazwa jest słabo czytelna: kontrast ${now}, a potrzeba ${least}.`,
      (now, least) => `Drugi tekst jest słabo czytelny: kontrast ${now}, a potrzeba ${least}.`,
      (now, least) => `Ikona jest słabo widoczna: kontrast ${now}, a potrzeba ${least}.`,
      (now, least) => `Ramka jest prawie niewidoczna na panelu: kontrast ${now}, a potrzeba ${least}.`,
    ],
  },
  ru: {
    look: "Вид",
    ofTemplate: "Как в шаблоне",
    state: "Состояние",
    states: ["Выключено", "Включено"],
    icon: "Значок",
    image: "Картинка",
    name: "Название",
    size: "Размер",
    high: "Высота",
    wide: "Ширина",
    tone: "Тон",
    colours: "Цвета",
    choose: "Выбрать…",
    removeIcon: "Убрать значок",
    removeImage: "Убрать картинку",
    showName: "Показывать на кнопке",
    changed: "Точкой отмечены изменённые",
    backToTone: "Вернуть цвета тона",
    eight: ["Фон", "При касании", "Текст", "Значок", "Рамка", "Ореол", "Тень", "Диск"],
    bad: [
      (now, least) => `Название плохо читается: контраст ${now}, а нужно ${least}.`,
      (now, least) => `Второй текст плохо читается: контраст ${now}, а нужно ${least}.`,
      (now, least) => `Значок плохо видно: контраст ${now}, а нужно ${least}.`,
      (now, least) => `Рамку почти не видно на панели: контраст ${now}, а нужно ${least}.`,
    ],
  },
  ja: {
    look: "見た目",
    ofTemplate: "テンプレートのまま",
    state: "状態",
    states: ["オフ", "オン"],
    icon: "アイコン",
    image: "画像",
    name: "名前",
    size: "サイズ",
    high: "高さ",
    wide: "幅",
    tone: "トーン",
    colours: "色",
    choose: "選択…",
    removeIcon: "アイコンを削除",
    removeImage: "画像を削除",
    showName: "ボタンに表示する",
    changed: "点は変更した色です",
    backToTone: "トーンの色に戻す",
    eight: ["背景", "タッチ時", "文字", "アイコン", "枠線", "光彩", "影", "円"],
    bad: [
      (now, least) => `名前が読みにくくなっています。コントラストは ${now} で、${least} 必要です。`,
      (now, least) => `2 つ目の文字が読みにくくなっています。コントラストは ${now} で、${least} 必要です。`,
      (now, least) => `アイコンが見えにくくなっています。コントラストは ${now} で、${least} 必要です。`,
      (now, least) => `枠線がパネルの上でほとんど見えません。コントラストは ${now} で、${least} 必要です。`,
    ],
  },
  ko: {
    look: "모양",
    ofTemplate: "템플릿 그대로",
    state: "상태",
    states: ["꺼짐", "켜짐"],
    icon: "아이콘",
    image: "이미지",
    name: "이름",
    size: "크기",
    high: "높이",
    wide: "너비",
    tone: "톤",
    colours: "색",
    choose: "고르기…",
    removeIcon: "아이콘 제거",
    removeImage: "이미지 제거",
    showName: "버튼에 보이기",
    changed: "점은 바꾼 색이에요",
    backToTone: "톤의 색으로 되돌리기",
    eight: ["배경", "누를 때", "글자", "아이콘", "테두리", "후광", "그림자", "원판"],
    bad: [
      (now, least) => `이름이 잘 읽히지 않아요. 대비가 ${now}인데 ${least}이 필요해요.`,
      (now, least) => `두 번째 글자가 잘 읽히지 않아요. 대비가 ${now}인데 ${least}이 필요해요.`,
      (now, least) => `아이콘이 잘 보이지 않아요. 대비가 ${now}인데 ${least}이 필요해요.`,
      (now, least) => `테두리가 패널에서 거의 보이지 않아요. 대비가 ${now}인데 ${least}이 필요해요.`,
    ],
  },
  "zh-Hans": {
    look: "外观",
    ofTemplate: "与模板相同",
    state: "状态",
    states: ["关", "开"],
    icon: "图标",
    image: "图片",
    name: "名称",
    size: "大小",
    high: "高",
    wide: "宽",
    tone: "色调",
    colours: "颜色",
    choose: "选择…",
    removeIcon: "移除图标",
    removeImage: "移除图片",
    showName: "在按钮上显示",
    changed: "带点的是你改过的",
    backToTone: "恢复色调的颜色",
    eight: ["背景", "按下时", "文字", "图标", "边框", "光晕", "阴影", "圆盘"],
    bad: [
      (now, least) => `名称不易看清：对比度为 ${now}，需要 ${least}。`,
      (now, least) => `第二行文字不易看清：对比度为 ${now}，需要 ${least}。`,
      (now, least) => `图标不易看清：对比度为 ${now}，需要 ${least}。`,
      (now, least) => `边框在面板上几乎看不见：对比度为 ${now}，需要 ${least}。`,
    ],
  },
};

const CSS = `
.editor-gestures[data-room] { grid-template-columns: repeat(4, minmax(max-content, 1fr)); }
[data-room] .editor-gestures__does { width: 0; min-width: 100%; }
.room { display: flex; align-self: stretch; align-items: center; gap: 8px; min-height: 32px; }
.room > b { flex: none; width: 84px; font-weight: 600; }
.room__tile { box-sizing: border-box; flex: none; width: 32px; height: 32px; border: 1px solid var(--plinth-color-border-default); border-radius: 6px; }
.room__what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--plinth-color-button-secondary-text-rest); }
.room .room__square { flex: none; width: 32px; padding: 0; }
.room__step { width: 28px; height: 28px; padding: 0; }
.room__tones { display: flex; gap: 4px; }
.room__tones > button { box-sizing: border-box; width: 25px; height: 25px; padding: 0; border: 2px solid; border-radius: 6px; }
.room__colours { display: grid; grid-template-columns: repeat(4, 1fr); align-self: stretch; gap: 6px 8px; }
.room__colours > button { display: flex; align-items: center; gap: 7px; min-width: 0; padding: 3px; border: 0; background: none; color: inherit; font: inherit; text-align: start; }
.room__colours i { box-sizing: border-box; flex: none; width: 22px; height: 22px; border: 1px solid; border-radius: 5px; }
.room__colours > button::after { flex: none; width: 5px; height: 5px; border-radius: 5px; background: currentcolor; content: ""; }
.room__bad { margin: 0; padding-inline-start: 8px; border-inline-start: 3px solid var(--plinth-color-tone-warning-icon); font-size: 12px; line-height: 16px; }
`;

/** The languages that write decimals with a comma. */
const COMMA: UiLanguage[] = ["de", "es", "fr", "pt-BR", "pl", "ru"];

export type LookRoom = { css: string; html: string; tab: string; does: string };

/** The whole look in `tag`: of a button of two states, or of one without them, which has a size instead. */
export function lookRoom(tag: UiLanguage, of: "states" | "size"): LookRoom {
  const say = TEXTS[tag];
  const number = (one: string) => (COMMA.includes(tag) ? one.replace(".", ",") : one);
  const row = (name: string, rest: string) => `<div class="room"><b>${name}</b>${rest}</div>`;
  const button = (text: string) => `<button type="button" class="settings-window__button">${text}</button>`;
  const remove = (what: string) =>
    `<button type="button" class="settings-window__button room__square" title="${what}" aria-label="${what}"></button>`;
  const picture = (name: string, file: string, what: string) =>
    row(name, `<span class="room__tile"></span><span class="room__what" title="${file}">${file}</span>${button(say.choose)}${remove(what)}`);
  const step = (sign: string) => `<button type="button" class="settings-window__button room__step">${sign}</button>`;
  // The first one is none, and says so: what its tab cuts is whole there.
  const tones = Array.from({ length: 13 }, (_, at) => `<button type="button"${at === 0 ? ` title="${say.ofTemplate}"` : ""}></button>`);
  const states = say.states.map((one, at) => `<button type="button" class="editor-choices__one" aria-pressed="${at === 1}">${one}</button>`);
  return {
    css: CSS,
    tab: say.look,
    does: say.ofTemplate,
    html: [
      of === "states" ? row(say.state, `<div class="editor-choices">${states.join("")}</div>`) : "",
      picture(say.icon, "game:lorc/crossed-swords", say.removeIcon),
      picture(say.image, "images/the-gates-of-the-burning-fortress.png", say.removeImage),
      row(say.name, `<label><input type="checkbox" checked> ${say.showName}</label>`),
      of === "size"
        ? row(say.size, `<span>${say.high}</span>${step("−")}<span>2</span>${step("+")}<span>${say.wide}</span>${step("−")}<span>2</span>${step("+")}`)
        : "",
      row(say.tone, `<div class="room__tones">${tones.join("")}</div>`),
      row(say.colours, `<span class="room__what">${say.changed}</span>${button(say.backToTone)}`),
      `<div class="room__colours">${say.eight.map((one) => `<button type="button"><i></i><span>${one}</span></button>`).join("")}</div>`,
      ...say.bad.map((bad, at) => `<p class="room__bad">${bad(number("1.2"), at < 2 ? number("4.5") : "3")}</p>`),
    ].join(""),
  };
}

/** Puts `room` in the card there is, in place of what its gesture does, with the tab of the look. It runs in the page. */
export function putLookRoom({ css, html, tab, does }: LookRoom): void {
  const style = document.createElement("style");
  style.textContent = css;
  document.head.append(style);
  const tabs = document.querySelector<HTMLElement>(".editor-gestures")!;
  tabs.dataset.room = "";
  if (tabs.childElementCount === 3) {
    const look = tabs.lastElementChild!.cloneNode(true) as HTMLElement;
    look.children[0].textContent = tab;
    look.children[1].textContent = does;
    tabs.append(look);
  }
  document.querySelector(".editor-gestures__panel")!.innerHTML = html;
}
