/** The words the tray says too, in the same letters. `host-texts.test.ts` checks it. */
export const common = {
  builtIn: "Built-in",
  myTemplates: "My templates",
  none: "(none)",
  invalid: (name: string): string => `${name} (invalid)`,
  locked: "Panel locked: unlock it to change template",
  importProfile: "Import Stream Deck profile…",
  reloadTemplates: "Reload templates",
  openTemplatesFolder: "Open templates folder",
};
