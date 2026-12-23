// `for…of` and spreads over the collections of the language are loops over the numbers of their entries, without an
// iterator (009 contracts/cursors.md). A class with its own iterator is asked for it.
function names(all: Set<string>): string {
  let out = "";
  for (const name of all) {
    if (name === "b") {
      continue;
    }
    out += name;
  }
  return out;
}

function sum(all: Map<string, number>): number {
  let total = 0;
  for (const [name, value] of all) {
    if (name === "stop") {
      break;
    }
    total += value;
  }
  return total;
}

function listed(all: Set<string>): string[] {
  return ["z", ...all];
}

class Countdown implements Iterable<number> {
  constructor(private readonly from: number) {}

  *[Symbol.iterator](): Generator<number, void, unknown> {
    for (let at = this.from; at > 0; at -= 1) {
      yield at;
    }
  }
}

function counted(all: Countdown): string {
  let out = "";
  for (const at of all) {
    out += at;
  }
  return out;
}

export function run(): string {
  const ages = new Map([["ann", 1], ["bob", 2], ["stop", 4], ["cid", 8]]);
  const parts = [names(new Set(["a", "b", "c"])), sum(ages), listed(new Set(["d", "e"])).join("-")];
  return `${parts.join(";")};${counted(new Countdown(3))}`;
}
