// `using` disposes of its resource on every way out of the block, the last one first (FR-011).
const log: string[] = [];

class Resource {
  constructor(readonly name: string) {
    log.push(`+${name}`);
  }

  [Symbol.dispose](): void {
    log.push(`-${this.name}`);
  }
}

function left(early: boolean): string {
  using outer = new Resource("outer");
  if (early) {
    return outer.name;
  }
  using inner = new Resource("inner");
  return inner.name;
}

function thrown(): void {
  using held = new Resource("held");
  throw new Error(held.name);
}

function looped(): void {
  for (const name of ["one", "two"]) {
    using item = new Resource(name);
    if (item.name === "one") {
      continue;
    }
    break;
  }
}

function absent(): void {
  using nothing = null;
  log.push(`${nothing}`);
}

export function run(): string {
  log.push(left(true), left(false));
  try {
    thrown();
  } catch (error) {
    log.push(error instanceof Error ? error.message : "");
  } finally {
    log.push("finally");
  }
  looped();
  absent();
  return log.join(" ");
}
