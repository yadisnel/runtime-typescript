// A promise holds the error it rejects with, so the error is in the heap when the promise is: when nothing waits for it, and
// when its value may be one of the module.
class Refused extends Error {
  readonly box: { n: number };
  constructor(box: { n: number }) {
    super("refused");
    this.box = box;
  }
}

const kept: Promise<void>[] = [];
const shared = { n: 0 };

async function soon(): Promise<void> {
  await Promise.resolve();
  throw new Refused({ n: 1 });
}

async function late(): Promise<void> {
  await Promise.resolve();
  throw new Refused({ n: 2 });
}

async function later(): Promise<void> {
  await Promise.resolve();
  throw new Refused({ n: 3 });
}

// It is no `async` function, and the promise it gives is one that it made before.
function through(): Promise<void> {
  const made = later();
  return made;
}

async function some(n: number): Promise<{ n: number }> {
  if (n > 1) {
    throw new Refused({ n: 4 });
  }
  return { n };
}

// Its promise is that of `some`, whose value lives as long as the one of the module.
async function either(n: number): Promise<{ n: number }> {
  return n === 0 ? shared : some(n);
}

async function waited(): Promise<number> {
  try {
    await either(2);
    await soon();
  } catch (error) {
    return error instanceof Refused ? error.box.n : 0;
  }
  return 0;
}

// The server calls it for each request.
export async function fetch(): Promise<number> {
  kept.push(late());
  kept.push(through());
  return waited();
}
