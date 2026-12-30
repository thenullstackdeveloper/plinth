import type { UiLanguage } from "./languages";

/**
 * The calls every function of the catalogues is tried with, by its path (`settings.fits`): each one the
 * list of its arguments. A text among them is written `‹name›`, to look for it in what comes out.
 */
export const cases: Record<string, unknown[][]> = {
  "panel.question.title": [["‹asked›"]],
  "panel.question.text": [["‹app›", "‹uses›"]],
  "panel.question.keep": [["‹onPanel›"]],
  "panel.failed.press": [["‹button›"]],
  "panel.templateError.title": [["‹name›"]],
  "panel.where.page": [[3, 12]],
  "panel.where.pageNamed": [[3, 12, "‹name›"]],
  "panel.where.folder": [["‹path›"]],
  "panel.where.folderNamed": [["‹path›", "‹name›"]],
  "panel.where.folderPage": [["‹path›", 3, 12]],
  "panel.where.folderPageNamed": [["‹path›", 3, 12, "‹name›"]],
  "applications.templateFor": [["‹name›"]],
  "applications.removeOne": [["‹name›"]],
  "common.invalid": [["‹name›"]],
  "editor.longPress": [["‹what›"]],
  "editor.doubleTap": [["‹what›"]],
  "editor.open": [["‹what›"]],
  "editor.goTo": [["‹what›"]],
  "editor.page": [["‹what›"]],
  "editor.folder": [["‹what›"]],
  "editor.held": [["‹what›"]],
  "editor.repeated": [["‹what›"]],
  "editor.looped": [["‹what›", 1500]],
  "editor.steps": [
    [1, "‹all›"],
    [3, "‹all›"],
    [16, "‹all›"],
  ],
  "editor.wait": [[200]],
  "editor.keyFor": [["‹what›", 800]],
  "editor.doubleTapWaits": [[300]],
  "editor.longPressAt": [[400]],
  "editor.notHere": [["‹name›"]],
  "editor.noLauncher": [["‹name›"]],
  "editor.stateAbove": [["‹value›"]],
  "editor.stateBelow": [["‹value›"]],
  "editor.stepsOf": [[1, 16], [3, 16], [16, 16]],
  "editor.msOf": [[1080, 3000]],
  "editor.notInYours": [["‹yours›", "‹other›"]],
  "editor.inTheWay": [["‹label›"]],
  "editor.copied": [["‹what›"]],
  "editor.notInTemplate": [["‹id›"]],
  "editor.altGrTypes": [["‹sign›", "‹keys›"]],
  "editor.useInstead": [["‹keys›"]],
  "editor.numpad": [["‹sign›"]],
  "editor.goesToCopy": [["‹name›"]],
  "editor.savedCopy": [["‹name›"]],
  "editor.savedAway": [["‹name›"]],
  "editor.savedNotShown": [["‹name›"]],
  "editor.elsewhere": [["‹name›", "‹other›"]],
  "editor.unsavedIn": [["‹name›"]],
  "editor.still": [["‹applications›"]],
  "importing.becomes": [
    ["‹profile›", "‹template›", 1, 1],
    ["‹profile›", "‹template›", 1, 12],
    ["‹profile›", "‹template›", 3, 1],
    ["‹profile›", "‹template›", 3, 12],
  ],
  "importing.nothing": [["‹profile›"]],
  "importing.cell": [["‹page›", "‹row›", "‹col›"]],
  "importing.importedHere": [["‹path›"]],
  "importing.importedElsewhere": [["‹path›"]],
  "importing.saved": [["‹path›"]],
  "settings.template.asking": [["‹name›"]],
  "settings.template.inUse": [["‹app›"]],
  "settings.template.inUseOver": [["‹app›", "‹name›"]],
  "settings.template.missing": [["‹name›"]],
  "settings.template.refused": [["‹name›"]],
  "settings.map.display": [["‹name›", "‹size›"]],
  "settings.map.mainDisplay": [["‹name›", "‹size›"]],
  "settings.map.main": [["‹name›"]],
  "settings.map.notConnected": [["‹name›"]],
  "settings.map.unfit": [["‹name›"]],
  "settings.map.fullScreenOn": [["‹name›"]],
  "settings.map.windowOn": [["‹name›"]],
  "settings.keySize.fits": [
    [1, 1],
    [1, 7],
    [3, 1],
    [3, 8],
  ],
  "settings.language.system": [["‹name›"]],
  "settings.check.button": [["‹id›", "‹text›", "‹background›", "‹ratio›", "‹needed›"]],
  "settings.check.languages": [[["‹name›", "‹name›"]]],
  "settings.check.missing": [
    ["‹name›", 1],
    ["‹name›", 12],
  ],
  "settings.check.theme": [["‹text›", "‹background›", "‹ratio›", "‹needed›"]],
};

/** The keys that many keyboards write as the English one does. */
const NAMED_AS_IN_ENGLISH = [
  "esc", "backspace", "tab", "enter", "ctrl", "shift", "alt", "win",
  "home", "end", "pageup", "pagedown", "insert", "delete", "capslock", "numlock",
  "scrolllock", "printscreen", "numenter",
].map((key) => `editor.keys.${key}`);

/** The applications Plinth knows that are called the same everywhere. */
const BRANDS = [
  "discord", "spotify", "steam", "battlenet", "slack", "telegram", "whatsapp", "onepassword", "razer", "gemini",
].map((name) => `editor.launchers.${name}`);

/** The texts that are written in a language as in English, by their paths. */
export const sameAsEnglish: Partial<Record<UiLanguage, string[]>> = {
  es: ["editor.msUnit", "editor.aMacro", ...BRANDS, "settings.panel", "settings.map.display", "editor.panel", "editor.numpad", "editor.keys.esc", "editor.keys.tab", "editor.keys.ctrl", "editor.keys.alt", "editor.keys.win", "editor.keys.insert"],
  "pt-BR": ["editor.msUnit", "editor.aMacro", ...BRANDS, "settings.map.display", "editor.numpad", "editor.keys.menu", ...NAMED_AS_IN_ENGLISH],
  fr: ["editor.msUnit", "editor.aMacro", "editor.application", "editor.actionOfPlinth", ...BRANDS, "applications.title", "panel.page", "settings.sections", "settings.applications", "settings.map.display", "settings.motion.title", "editor.pages", "editor.page", "editor.numpad", "editor.keys.tab", "editor.keys.ctrl", "editor.keys.alt", "editor.keys.win", "editor.keys.menu"],
  de: ["editor.msUnit", "editor.name", "editor.launchers.browser", ...BRANDS, "settings.panel", "settings.buttons", "settings.map.display", "editor.buttons", "editor.panel", "editor.numpad", "editor.keys.esc", "editor.keys.tab", "editor.keys.alt", "editor.keys.win"],
  pl: ["editor.msUnit", ...BRANDS, "panel.where.folder", "panel.where.folderNamed", "settings.panel", "settings.map.display", "editor.panel", "editor.folder", "editor.numpad", "editor.keys.menu", ...NAMED_AS_IN_ENGLISH],
  ru: [...BRANDS, "settings.map.display", "editor.numpad", ...NAMED_AS_IN_ENGLISH],
  ko: [...BRANDS, "settings.map.display", "editor.numpad", ...NAMED_AS_IN_ENGLISH],
  "zh-Hans": [...BRANDS, "editor.numpad", "editor.keys.esc", "editor.keys.tab", "editor.keys.ctrl", "editor.keys.shift", "editor.keys.alt", "editor.keys.win", "editor.keys.home", "editor.keys.end", "editor.keys.pageup", "editor.keys.pagedown", "editor.keys.insert", "editor.keys.delete", "editor.keys.capslock", "editor.keys.numlock", "editor.keys.scrolllock", "editor.keys.printscreen"],
  ja: [...BRANDS, "editor.numpad", ...NAMED_AS_IN_ENGLISH],
};
