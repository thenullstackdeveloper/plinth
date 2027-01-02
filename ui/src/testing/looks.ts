/** The drawings Plinth brings, the same files the program reads. */
const drawings = import.meta.glob<string>("../../../plugins/*/looks/*.svg", { query: "?raw", import: "default" });

/** What `widget_looks` answers: each drawing by its name, `performance-meter/radar`. */
export async function looksOfPlinth(): Promise<Record<string, string>> {
  const all = Object.entries(drawings).map(async ([path, load]) => {
    const [, plugin, look] = /plugins\/([^/]+)\/looks\/(.+)\.svg$/.exec(path)!;
    return [`${plugin}/${look}`, await load()] as const;
  });
  return Object.fromEntries(await Promise.all(all));
}
