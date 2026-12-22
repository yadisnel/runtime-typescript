import { Date } from "./rt:lang/date.ts";
import { stringify, stringify$2, stringify$3 } from "./rt:lang/json.ts";

interface Event {
  at: Date;
  ended?: Date | null;
}

class Failure extends Error {
  override name = "Failure";
  status = 500;
}

function text(value: string | undefined): string {
  return value === undefined ? "undefined" : value;
}

function dates(lines: string[]): void {
  const valid = new Date(0);
  const invalid = new Date(NaN);
  const event: Event = { at: valid, ended: invalid };
  const held: unknown = invalid;
  lines.push(text(stringify(valid)), text(stringify(invalid)), text(stringify(event)), text(stringify(held)));
  lines.push(text(stringify([valid, invalid, null])), text(stringify$3({ at: valid }, null, 1)));
  const seen: string[] = [];
  const replaced = stringify$2(event, (key, value) => {
    seen.push(`${key}:${value === null ? "null" : typeof value}`);
    return value;
  });
  lines.push(text(replaced), seen.join(" "), text(stringify$2(event, ["ended"])));
}

function failures(lines: string[]): void {
  const error = new RangeError("far", { cause: new Error("near") });
  const coded = new TypeError("bad");
  coded.code = "ERR_BAD";
  const held: unknown = error;
  lines.push(text(stringify(error)), text(stringify(coded)), text(stringify(new Failure("x"))), text(stringify(held)));
  lines.push(`${Object.keys(error).length} ${Object.keys(coded).join()} ${Object.keys(new Failure("x")).join()}`);
  lines.push(text(stringify$2(error, ["message", "cause"])), text(stringify$2({ error }, (key, value) => value)));
}

export function run(): string {
  const lines: string[] = [];
  dates(lines);
  failures(lines);
  return lines.join("\n");
}
