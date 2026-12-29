import type { Reason } from "../adapters/panelApi";

/** A reason in a line: in the language of Plinth, and its original in English after it, in brackets, if it has one. */
export function ReasonText({ reason: { message, original } }: { reason: Reason }) {
  if (original === null) return message;
  return (
    <>
      {message} (<span lang="en">{original}</span>)
    </>
  );
}
