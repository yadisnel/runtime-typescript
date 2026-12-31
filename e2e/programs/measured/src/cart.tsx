import { island } from "rt:ui";

function pressed(): void {
  throw new RangeError("out of range");
}

/** An island whose button fails. */
export const Fails = island(
  () => <button type="button" onClick={pressed}>Fail</button>,
  { name: "cart" },
);
