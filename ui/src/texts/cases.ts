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

/** The texts that are written in a language as in English, by their paths. */
export const sameAsEnglish: Partial<Record<UiLanguage, string[]>> = {
  es: ["settings.panel", "settings.map.display"],
  "pt-BR": ["settings.map.display"],
  fr: ["applications.title", "panel.page", "settings.sections", "settings.applications", "settings.map.display", "settings.motion.title"],
  de: ["settings.panel", "settings.map.display"],
  pl: ["panel.where.folder", "panel.where.folderNamed", "settings.panel", "settings.map.display"],
  ru: ["settings.map.display"],
  ko: ["settings.map.display"],
};
