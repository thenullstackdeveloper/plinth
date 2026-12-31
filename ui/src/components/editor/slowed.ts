import { useEffect, useRef, useState } from "react";

import { slowedPictures, type Editor, type EditorImage } from "../../adapters/panelApi";

/**
 * The slowed ones of `drawings`, the pictures of the template `editor` and those chosen since, each by the URI of its
 * picture. They are asked for only while they are `wanted`, and once: until they come, or if they do not, there is
 * none. By its URI, an answer that comes when the draft is another one is of no other picture.
 */
export function useSlowed(
  editor: Pick<Editor, "key" | "revision"> | null,
  drawings: Record<string, EditorImage>,
  wanted: boolean,
): ReadonlyMap<string, string> {
  const [slowed, setSlowed] = useState<ReadonlyMap<string, string>>(new Map());
  const asked = useRef(new Set<string>());

  useEffect(() => {
    if (!wanted || editor === null) return;
    // Only one that moves has a still one. One just saved has two names, and is the same.
    const lacking = new Map<string, string>();
    for (const [name, { uri, still }] of Object.entries(drawings)) {
      if (still !== undefined && !asked.current.has(uri)) lacking.set(uri, name);
    }
    if (lacking.size === 0) return;
    for (const uri of lacking.keys()) asked.current.add(uri);
    slowedPictures(editor.key, editor.revision, [...lacking.values()]).then(
      (made) => {
        const more = [...lacking].flatMap(([uri, name]) => (made[name] === undefined ? [] : [[uri, made[name]] as const]));
        setSlowed((before) => new Map([...before, ...more]));
      },
      // They go on as they are drawn, and are asked for again with the next change.
      () => {
        for (const uri of lacking.keys()) asked.current.delete(uri);
      },
    );
  });

  return slowed;
}
