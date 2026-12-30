/**
 * A text whose names come between grave accents, as Rust and the catalogues write them: each name is
 * code, without its accents. An accent without its pair, or two with nothing between them, stay as they came.
 */
export function WithNames({ text }: { text: string }) {
  // Every other part is a pair of accents and what is between them.
  return text.split(/(`[^`]*`)/).map((part, index) =>
    index % 2 === 1 && part !== "``" ? (
      <code className="plinth-name" key={index}>
        {part.slice(1, -1)}
      </code>
    ) : (
      part
    ),
  );
}
