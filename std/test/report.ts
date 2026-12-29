// What a process that runs tests tells `rt test` (055 FR-002): one line of JSON for each thing that happens, after a mark
// that tells it from the lines that the tests write themselves.

import { terminalWrite } from "../cli/native.ts";
import { STDOUT } from "../cli/style.ts";
import { ExpectationError } from "./errors.ts";

/** What starts a line of the report: `rt test` reads the same in `crates/rt-cli/src/cmd/test/records.rs`. */
const MARK = "\u001ert-test ";

/** The fields of a record, whose values are JSON already. */
type Fields = readonly (readonly [name: string, json: string])[];

/** The names of the suites of the test that runs and its own, or `null` between two tests. */
let current: string | null = null;
/** How many snapshots without a name the test that runs has taken. */
let taken = 0;

export function record(kind: string, fields: Fields): void {
  const members = [["kind", JSON.stringify(kind)] as const, ...fields];
  const json = members.map(([name, value]) => `${JSON.stringify(name)}:${value}`).join(",");
  // A line that a test left without its end does not hide the mark.
  terminalWrite(STDOUT, `\n${MARK}{${json}}\n`);
}

/** Says that a test begins, or that none runs with `null`. */
export function enter(name: string | null): void {
  current = name;
  taken = 0;
}

/** Tells the text of a snapshot, which `rt test` compares with the one that is stored. */
export function noteSnapshot(name: string | undefined, text: string): void {
  if (current === null) {
    throw new ExpectationError("a snapshot belongs to a test, and none is running");
  }
  taken += name === undefined ? 1 : 0;
  const key = `${current} > ${name ?? String(taken)}`;
  record("snapshot", [["key", JSON.stringify(key)], ["text", JSON.stringify(text)]]);
}
