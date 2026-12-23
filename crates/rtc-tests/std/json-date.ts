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
  lines.push(text(JSON.stringify(valid)), text(JSON.stringify(invalid)), text(JSON.stringify(event)), text(JSON.stringify(held)));
  lines.push(text(JSON.stringify([valid, invalid, null])), text(JSON.stringify({ at: valid }, null, 1)));
  const seen: string[] = [];
  const replaced = JSON.stringify(event, (key, value) => {
    seen.push(`${key}:${value === null ? "null" : typeof value}`);
    return value;
  });
  lines.push(text(replaced), seen.join(" "), text(JSON.stringify(event, ["ended"])));
}

function failures(lines: string[]): void {
  const error = new RangeError("far", { cause: new Error("near") });
  const coded = new TypeError("bad");
  coded.code = "ERR_BAD";
  const held: unknown = error;
  lines.push(text(JSON.stringify(error)), text(JSON.stringify(coded)), text(JSON.stringify(new Failure("x"))), text(JSON.stringify(held)));
  lines.push(`${Object.keys(error).length} ${Object.keys(coded).join()} ${Object.keys(new Failure("x")).join()}`);
  lines.push(text(JSON.stringify(error, ["message", "cause"])), text(JSON.stringify({ error }, (key, value) => value)));
}

export function run(): string {
  const lines: string[] = [];
  dates(lines);
  failures(lines);
  return lines.join("\n");
}
