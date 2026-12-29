/** What the section of the applications says. */
export const applications = {
  title: "Applications",
  listed: "Applications with a template",
  empty: "Pick a template for a game or an application, and it comes up when you are using it.",
  add: "Add application…",
  /** The row of one of them. */
  templateFor: (name: string): string => `Template for ${name}`,
  choose: "Choose a template…",
  chooseToAdd: "Choose a template to add it",
  remove: "Remove",
  removeOne: (name: string): string => `Remove ${name}`,
  back: "Back",
  /** While one is being added. */
  adding: "Add an application",
  noneOpen: "No other application is open.",
  launcher: "Started from a launcher? Open the game first and pick it here, not the launcher.",
  file: "Choose a file…",
  cancel: "Cancel",
};
