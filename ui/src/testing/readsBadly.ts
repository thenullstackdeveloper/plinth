/** Something that reads badly, as it is said: its name, the contrast it has and the one it takes. */
export type SaidBadly = [what: "name" | "second text" | "icon" | "border", now: number, takes: number];

/**
 * What the English `text` says that reads badly, in its order, whatever the words around it: each thing is
 * followed by its contrast, and that by the one it takes, which several can share. A thing that is named without
 * a contrast, as in `it has no icon`, is not one of them.
 */
export function saidBadly(text: string): SaidBadly[] {
  const all = [...text.matchAll(/\b(name|second text|icon|border)\b|\d+(?:\.\d+)?/gi)].map(([one]) => one.toLowerCase());
  return all.flatMap((what, at) => {
    const now = Number(all[at + 1]);
    if (!Number.isNaN(Number(what)) || Number.isNaN(now)) return [];
    const takes = all.slice(at + 2).map(Number).find((one) => one === 3 || one === 4.5);
    return [[what, now, takes ?? NaN] as SaidBadly];
  });
}

/** How many sentences `text` has: the point of a number ends none. */
export const sentencesIn = (text: string): number => text.match(/[.。](?!\d)/g)?.length ?? 0;
