import type { Reason } from "../adapters/panelApi";
import { WithNames } from "./WithNames";

/** A reason in a line: in the language of Plinth, and its original in English after it, in brackets, if it has one. */
export function ReasonText({ reason: { message, original } }: { reason: Reason }) {
  if (original === null) return <WithNames text={message} />;
  return (
    <>
      <WithNames text={message} /> (
      <span lang="en">
        <WithNames text={original} />
      </span>
      )
    </>
  );
}
