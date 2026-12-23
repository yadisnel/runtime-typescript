const log: string[] = [];
class Held {
  left: number;
  constructor(readonly name: string, count: number) { this.left = count; log.push(`+${name}`); }
  [Symbol.dispose](): void { log.push(`-${this.name}`); }
}
function plain(): void {
  for (using held = new Held("a", 3); held.left > 0; held.left -= 1) {
    if (held.left === 2) continue;
    log.push(`${held.left}`);
  }
  log.push("after");
}
function early(): number {
  for (using one = new Held("b", 1), two = new Held("c", 2); ; ) {
    if (two.left === 0) return one.left;
    two.left -= 1;
  }
}
function leaves(): void {
  for (using held = new Held("d", 9); ; ) {
    if (held.left < 9) break;
    held.left -= 1;
  }
  try {
    for (using held = new Held("e", 1); held.left > 0; ) throw new Error("x");
  } catch (error) {
    log.push(error instanceof Error ? error.message : "?");
  }
  for (using nothing = null; log.length < 0; ) log.push(`${nothing}`);
}
// The closures of each step see the same value, which is disposed of once.
function shared(): string {
  const kept: (() => string)[] = [];
  outer: for (using held = new Held("f", 2), other = { [Symbol.dispose]: () => { log.push("other"); } }; held.left > 0; held.left--) {
    for (using inner = new Held("g", 1); ; ) {
      kept.push(() => `${held.name}${held.left}${inner.name}${other === null}`);
      continue outer;
    }
  }
  return kept.map((read) => read()).join();
}

class Slow {
  constructor(readonly name: string) {}
  async [Symbol.asyncDispose](): Promise<void> {
    log.push(`<${this.name}`);
    await null;
    log.push(`${this.name}>`);
  }
}

for (await using slow = new Slow("top"), quick = new Held("m", 2); quick.left > 0; quick.left--) {
  log.push(`${slow.name}${quick.left}`);
}

async function waited(): Promise<string> {
  let text = "";
  for (await using slow = new Slow("s"), quick = new Held("q", 2); quick.left > 0; quick.left--) {
    await null;
    text += `${slow.name}${quick.left}`;
  }
  return text;
}

export async function run(): Promise<string> {
  plain();
  const given = early();
  leaves();
  const texts = [shared(), await waited()];
  return `${given} ${texts.join(" ")} ${log.join(" ")}`;
}
