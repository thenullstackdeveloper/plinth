import { useEffect, useRef, useState } from "react";

import { pictureCopies, type Editor, type EditorImage, type PictureCopy } from "../../adapters/panelApi";

type Copies = ReadonlyMap<string, string>;
const NONE: Copies = new Map();

/**
 * The copies of `drawings`, the pictures of the template `editor` and those chosen since, each by the URI of its
 * picture: standing still, or slowed; none without `copy`. They are asked for only while they are wanted, and once:
 * until they come, or if they do not, there is none. One that has none is its own copy, as on the panel. By its URI, an answer that comes when the draft is another one is
 * of no other picture.
 */
export function useCopies(
  editor: Pick<Editor, "key" | "revision"> | null,
  drawings: Record<string, EditorImage>,
  copy: PictureCopy | null,
): Copies {
  const [made, setMade] = useState<Record<PictureCopy, Copies>>({ still: NONE, balanced: NONE });
  const asked = useRef({ still: new Set<string>(), balanced: new Set<string>() });

  useEffect(() => {
    if (copy === null || editor === null) return;
    // One just saved has two names, and is the same.
    const there = asked.current[copy];
    const lacking = new Map<string, string>();
    for (const [name, { uri, moves }] of Object.entries(drawings)) {
      if (moves === true && !there.has(uri)) lacking.set(uri, name);
    }
    if (lacking.size === 0) return;
    for (const uri of lacking.keys()) there.add(uri);
    pictureCopies(copy, editor.key, editor.revision, [...lacking.values()]).then(
      (answer) => {
        const more = [...lacking].map(([uri, name]) => [uri, answer[name] ?? uri] as const);
        setMade((before) => ({ ...before, [copy]: new Map([...before[copy], ...more]) }));
      },
      // They are asked for again with the next change.
      () => {
        for (const uri of lacking.keys()) there.delete(uri);
      },
    );
  });

  return copy === null ? NONE : made[copy];
}
