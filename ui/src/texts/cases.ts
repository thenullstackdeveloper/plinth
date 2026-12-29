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
  "settings.language.system": [["‹name›"]],
};

/** The texts that are written in a language as in English, by their paths. */
export const sameAsEnglish: Partial<Record<UiLanguage, string[]>> = {};
