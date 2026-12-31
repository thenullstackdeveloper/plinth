import { expect, test } from "vitest";

import { CATALOGUES } from "./index";
import type { UiLanguage } from "./languages";

/** What the settings said before the window was taken for one that does not grow, and was written shorter for it. */
type Whole = {
  onlyFixed: string;
  notLargeNow: string;
  notMediumNow: string;
  notLargeNorMediumNow: string;
  /** Four rows of ten keys, and one of one. */
  fits: [string, string];
  windows: string;
  lookOfState: string;
  alsoChangesAll: string;
  chooseIt: string;
  chooseFile: string;
  /** Without a name in A, and with that of B. */
  notInYours: string;
};

const WHOLE: Record<UiLanguage, Whole> = {
  en: {
    onlyFixed: "Only for Fixed keys: Fill screen sizes keys itself",
    notLargeNow: "Large is too big here. It returns where it fits",
    notMediumNow: "Only Small fits here. Medium returns where it fits",
    notLargeNorMediumNow: "Only Small fits here. Large returns where it fits",
    fits: ["Your panel fits up to 4 rows × 10 keys", "Your panel fits up to 1 row × 1 key"],
    windows: "With the panel full screen, they go to the main display",
    lookOfState: "The size, and whether the name is seen, are the same in every state. Taking away its icon, its image or its tone goes back to the button’s.",
    alsoChangesAll: "What you change here changes every state, but for what each has of its own.",
    chooseIt: "Choose…",
    chooseFile: "Choose a file…",
    notInYours: "This button has no name in A. You are changing the B one.",
  },
  es: {
    onlyFixed: "Solo se aplica con Teclas fijas",
    notLargeNow: "Grande no cabe aquí. Vuelve si cabe",
    notMediumNow: "Solo cabe Pequeño. Mediano vuelve si cabe",
    notLargeNorMediumNow: "Solo cabe Pequeño. Grande vuelve si cabe",
    fits: ["Máximo: 4 filas × 10 teclas", "Máximo: 1 fila × 1 tecla"],
    windows: "Con el panel a pantalla completa, van a la pantalla principal",
    lookOfState: "El tamaño, y si se ve el nombre, son los mismos en todos los estados. Quitar su icono, su imagen o su tono es volver a los del botón.",
    alsoChangesAll: "Cambias todos los estados, salvo lo propio de cada uno.",
    chooseIt: "Elegir…",
    chooseFile: "Elegir un archivo…",
    notInYours: "Este botón no tiene nombre en A. Estás cambiando el que tiene en B.",
  },
  "pt-BR": {
    onlyFixed: "Só vale com Teclas fixas",
    notLargeNow: "Grande não cabe aqui. Volta quando couber",
    notMediumNow: "Só cabe Pequeno. Médio volta quando couber",
    notLargeNorMediumNow: "Só cabe Pequeno. Grande volta quando couber",
    fits: ["Espaço para até 4 linhas × 10 teclas", "Espaço para até 1 linha × 1 tecla"],
    windows: "Com o painel em tela cheia, vão para o monitor principal",
    lookOfState: "O tamanho, e se o nome aparece, são iguais em todos os estados. Remover o ícone, a imagem ou o tom dele é voltar aos do botão.",
    alsoChangesAll: "Você muda todos os estados, menos o próprio de cada um.",
    chooseIt: "Escolher…",
    chooseFile: "Escolher um arquivo…",
    notInYours: "Este botão não tem nome em A. Você está mudando o que ele tem em B.",
  },
  fr: {
    onlyFixed: "Seulement avec « Touches fixes »",
    notLargeNow: "Grande ne tient pas ici. Reviendra si possible",
    notMediumNow: "Seule Petite tient. Moyenne si possible",
    notLargeNorMediumNow: "Seule Petite tient. Grande si possible",
    fits: ["Place pour 4 lignes × 10 touches au plus", "Place pour 1 ligne × 1 touche au plus"],
    windows: "Panneau en plein écran : elles vont sur l’écran principal",
    lookOfState: "La taille et l’affichage du nom sont les mêmes dans tous les états. Retirer son icône, son image ou son ton, c’est revenir à ceux du bouton.",
    alsoChangesAll: "Vous changez tous les états, sauf ce qui leur est propre.",
    chooseIt: "Choisir…",
    chooseFile: "Choisir un fichier…",
    notInYours: "Ce bouton n’a pas de nom dans cette langue : A. Vous changez celui d’une autre : B.",
  },
  de: {
    onlyFixed: "Gilt nur bei „Feste Größe“",
    notLargeNow: "„Groß“ passt hier nicht. Es gilt, wo es passt",
    notMediumNow: "Hier passt nur „Klein“. „Mittel“ gilt, wo es passt",
    notLargeNorMediumNow: "Hier passt nur „Klein“. „Groß“ gilt, wo es passt",
    fits: ["Platz für bis zu 4 Zeilen × 10 Buttons", "Platz für bis zu 1 Zeile × 1 Button"],
    windows: "Bei Vollbild kommen sie auf den Hauptbildschirm",
    lookOfState: "Die Größe, und ob der Name zu sehen ist, sind in allen Zuständen gleich. Ohne eigenes Symbol, Bild oder eigenen Farbton gilt wieder das des Buttons.",
    alsoChangesAll: "Was du hier änderst, ändert alle Zustände, außer was jeder eigen hat.",
    chooseIt: "Auswählen…",
    chooseFile: "Datei auswählen…",
    notInYours: "Dieser Button hat keinen Namen auf A. Du änderst den auf B.",
  },
  pl: {
    onlyFixed: "Działa tylko z układem „Stały rozmiar”",
    notLargeNow: "Duży się tu nie mieści. Wróci, gdy się zmieści",
    notMediumNow: "Mieści się tylko Mały. Średni wróci, gdy się zmieści",
    notLargeNorMediumNow: "Mieści się tylko Mały. Duży wróci, gdy się zmieści",
    fits: ["Maksymalnie 4 wiersze × 10 przycisków", "Maksymalnie 1 wiersz × 1 przycisk"],
    windows: "Gdy panel jest na pełnym ekranie, trafiają na ekran główny",
    lookOfState: "Rozmiar i to, czy widać nazwę, są takie same we wszystkich stanach. Usunięcie ikony, obrazu lub tonu przywraca te z przycisku.",
    alsoChangesAll: "Zmieniasz tu wszystkie stany, oprócz tego, co mają własne.",
    chooseIt: "Wybierz…",
    chooseFile: "Wybierz plik…",
    notInYours: "Ten przycisk nie ma nazwy w tym języku: A. Zmieniasz nazwę w innym: B.",
  },
  ru: {
    onlyFixed: "Только для режима «Фикс. размер»",
    notLargeNow: "Большой пока не помещается",
    notMediumNow: "Средний пока не помещается",
    notLargeNorMediumNow: "Пока помещается только Малый",
    fits: ["Помещается до 4 рядов × 10 кнопок", "Помещается до 1 ряда × 1 кнопки"],
    windows: "С панелью во весь экран уходят на основной монитор",
    lookOfState: "Размер и показ названия одинаковы во всех состояниях. Если убрать свой значок, картинку или тон, вернутся те, что у кнопки.",
    alsoChangesAll: "Меняешь все состояния, кроме отличий.",
    chooseIt: "Выбрать…",
    chooseFile: "Выбрать файл…",
    notInYours: "У этой кнопки нет названия на языке «A». Ты меняешь название на языке «B».",
  },
  "zh-Hans": {
    onlyFixed: "仅用于“固定大小”，“填满屏幕”会自动调整大小",
    notLargeNow: "这里放不下“大”，放得下时会恢复",
    notMediumNow: "这里只放得下“小”，放得下时会恢复“中”",
    notLargeNorMediumNow: "这里只放得下“小”，放得下时会恢复“大”",
    fits: ["面板最多可放 4 行，每行 10 个按钮", "面板最多可放 1 行，每行 1 个按钮"],
    windows: "面板全屏显示时，窗口会移到主显示器",
    lookOfState: "大小和是否显示名称在所有状态下都一样。移除它的图标、图片或色调，就会恢复为按钮的。",
    alsoChangesAll: "在这里的更改会改变所有状态，各自单独设置的除外。",
    chooseIt: "选择…",
    chooseFile: "选择文件…",
    notInYours: "此按钮没有A名称。你正在更改B名称。",
  },
  ja: {
    onlyFixed: "「固定サイズ」のときのみ有効",
    notLargeNow: "「大」は収まりません。収まれば「大」に戻ります",
    notMediumNow: "収まるのは「小」だけ。収まれば「中」に戻ります",
    notLargeNorMediumNow: "収まるのは「小」だけ。収まれば「大」に戻ります",
    fits: ["4 行 × 10 ボタンまで収まります", "1 行 × 1 ボタンまで収まります"],
    windows: "パネルが全画面のとき、メインディスプレイに移動します",
    lookOfState: "サイズと、名前を表示するかどうかは、すべての状態で同じです。アイコン、画像、トーンを削除すると、ボタンのものに戻ります。",
    alsoChangesAll: "ここでの変更はすべての状態に反映されます。個別に設定したものは変わりません。",
    chooseIt: "選択…",
    chooseFile: "ファイルを選択…",
    notInYours: "このボタンにはAの名前がありません。Bの名前を変えています。",
  },
  ko: {
    onlyFixed: "‘버튼 크기 고정’에서만 적용돼요",
    notLargeNow: "‘크게’는 안 들어가요. 공간이 되면 돌아와요",
    notMediumNow: "여기엔 ‘작게’만 들어가요. ‘보통’은 공간이 되면 돌아와요",
    notLargeNorMediumNow: "여기엔 ‘작게’만 들어가요. ‘크게’는 공간이 되면 돌아와요",
    fits: ["버튼이 최대 4행 × 10열까지 들어가요", "버튼이 최대 1행 × 1열까지 들어가요"],
    windows: "패널이 전체 화면이면 주 모니터로 옮겨요",
    lookOfState: "크기와 이름 표시 여부는 모든 상태에서 같아요. 아이콘, 이미지, 톤을 제거하면 버튼의 것으로 돌아가요.",
    alsoChangesAll: "여기서 바꾸면 모든 상태가 바뀌어요. 따로 정한 것은 그대로예요.",
    chooseIt: "고르기…",
    chooseFile: "파일 고르기…",
    notInYours: "이 버튼에는 A 이름이 없어요. B 이름을 바꾸고 있어요.",
  },
};

for (const [tag, whole] of Object.entries(WHOLE) as [UiLanguage, Whole][]) {
  test(`nothing is said shorter for the window in ${tag}`, () => {
    const { settings, editor } = CATALOGUES[tag];
    const { keySize } = settings;
    expect({
      onlyFixed: keySize.onlyFixed,
      notLargeNow: keySize.notLargeNow,
      notMediumNow: keySize.notMediumNow,
      notLargeNorMediumNow: keySize.notLargeNorMediumNow,
      fits: [keySize.fits(4, 10), keySize.fits(1, 1)],
      windows: settings.windows.hint,
      lookOfState: editor.lookOfState,
      alsoChangesAll: editor.alsoChangesAll,
      chooseIt: editor.chooseIt,
      chooseFile: editor.chooseFile,
      notInYours: editor.notInYours("A", "B"),
    }).toEqual(whole);
  });

  test(`the template that takes the place of the one deleted is Night Shift in ${tag}`, () => {
    const { deleteChosen, deleteChosenReady } = CATALOGUES[tag].library;
    for (const said of [deleteChosen, deleteChosenReady]) expect(said.match(/`[^`]+`/g)).toEqual(["`Night Shift`"]);
  });
}
