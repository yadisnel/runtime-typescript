import { err, none, ok, some, type Option, type Result } from "rt:result";

interface Row {
  readonly name: string;
  readonly cells: readonly string[];
}

/** A row with strings of its own, after enough work not to be inlined. */
function row(at: number): Result<Row, Error> {
  const cells: string[] = [];
  for (let i = 0; i < 4; i += 1) {
    cells.push(`${at}/${i}`);
  }
  if (at % 7 === 3) {
    return err(new Error(`no row ${at}`));
  }
  if (cells.length !== 4) {
    return err(new TypeError("a short row"));
  }
  return ok({ name: `row ${at}`, cells });
}

/** The result of another function, or one of its own. */
function named(at: number): Result<Row, Error> {
  if (at % 5 === 4) {
    return err(new RangeError(`${at} is not a name`));
  }
  return row(at);
}

/** The first number of `list` over `least`. */
function first(list: readonly number[], least: number): Option<number> {
  for (const one of list) {
    if (one > least) {
      return some(one);
    }
  }
  return none;
}

/** Garbage, so that the collector runs while the results are in use. */
function noise(at: number): number {
  const lists: string[][] = [];
  for (let i = 0; i < 20; i += 1) {
    lists.push([`${at}`, `${i}`.repeat(50)]);
  }
  return lists.length;
}

export function run(): string {
  let sum = 0;
  let failed = 0;
  let names = "";
  const kept: Result<Row, Error>[] = [];
  for (let at = 0; at < 20000; at += 1) {
    const one = named(at);
    sum += noise(at);
    if (one.isOk()) {
      sum += one.value.cells.join("").length + one.value.name.length;
    } else {
      failed += one.error.message.length;
    }
    if (at % 4000 === 0) {
      kept.push(named(at + 1));
      names += one.match({ ok: (v) => v.name, err: (e) => e.message }) + ";";
    }
  }
  let previous = row(1);
  for (let at = 2; at < 6; at += 1) {
    const next = row(at);
    names += `${previous.isOk() ? previous.value.name : previous.error.message}|`;
    previous = next;
  }
  let over = 0;
  for (let least = 0; least < 9; least += 1) {
    over += first([1, 5, 8], least).unwrapOr(100);
  }
  const held = kept.map((one) => (one.isOk() ? (one.value.cells[3] ?? "") : one.error.message));
  return [sum, failed, names, over, held.join(" ")].join("\n");
}
