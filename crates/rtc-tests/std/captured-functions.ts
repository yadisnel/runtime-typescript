// A function that captures functions gives them to code that keeps what it gets in the heap, and what one request keeps
// is there for the next ones.
// @requests: 3
type Next = () => Promise<string>;
type Step = (own: { text: string }, next: Next) => Promise<string>;

const texts = ["a", "b"];
const steps: Step[] = [
  async (own, next) => own.text + await next(),
  async (own, next) => await next() + own.text,
];
const kept: { text: string }[] = [];
const waiting: Next[] = [];

function wrap(own: { text: string }, next: Next, step: Step): Next {
  return () => step(own, next);
}

function wrapTwice(own: { text: string }, next: Next, step: Step): () => Next {
  return () => () => step(own, next);
}

function keeper(make: () => { text: string }): () => void {
  return () => {
    kept.push(make());
  };
}

function later(own: { text: string }, next: Next): () => void {
  return () => {
    waiting.push(async () => own.text + await next());
  };
}

export async function run(): Promise<string> {
  const request = `${kept.length}`;
  const own = { text: "c" };
  let all: Next = async () => own.text;
  let twice: Next = async () => own.text;
  for (const step of steps) {
    all = wrap(own, all, step);
    twice = wrapTwice(own, twice, step)();
  }
  const folded = steps.reduceRight<Next>((next, step) => () => step(own, next), async () => "d");
  const waited = texts.reduceRight<Next>(
    (next, text) => async () => text + await next(),
    async () => "e",
  );
  keeper(() => ({ text: `f${request}` }))();
  later({ text: `g${request}` }, async () => `h${request}`)();
  const before: string[] = [];
  for (const wait of waiting) {
    before.push(await wait());
  }
  const made = [await all(), await twice(), await folded(), await waited()];
  return [...made, ...kept.map(({ text }) => text), ...before].join(" ");
}
