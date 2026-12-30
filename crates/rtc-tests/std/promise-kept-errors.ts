// The error of a promise lives as long as the promise, also when only the promise is kept (008 FR-003).
class Refused extends Error {}

class Pair {
  constructor(readonly first: number) {}
}

const KEPT = new Pair(1);
const waiting = new Map<number, Promise<Pair>>();

async function pairOf(count: number): Promise<Pair> {
  if (count > 1) {
    throw new Refused(`too many: ${count}`);
  }
  return new Pair(await Promise.resolve(count));
}

/** What it returns is a value that lives as long as the program or a promise. */
async function either(isKept: boolean, count: number): Promise<Pair> {
  return isKept ? KEPT : pairOf(count);
}

async function failing(count: number): Promise<Pair> {
  await Promise.resolve();
  throw new Refused(`failed: ${count}`);
}

function shared(count: number): Promise<Pair> {
  const known = waiting.get(count);
  if (known !== undefined) {
    return known;
  }
  const made = failing(count);
  waiting.set(count, made);
  return made;
}

async function told(work: () => Promise<Pair>): Promise<string> {
  try {
    return String((await work()).first);
  } catch (error) {
    return error instanceof Refused ? error.message : "other";
  }
}

export async function run(): Promise<string> {
  const lines = [await told(() => either(true, 2)), await told(() => either(false, 2))];
  lines.push(await told(() => either(false, 1)), await told(() => shared(3)), await told(() => shared(3)));
  return lines.join("\n");
}
