// A function that another one returns calls the functions it captures with what it captures. When code that is not known may
// call them, as those of `steps`, what it gives them and what it holds of what they return is in the heap. When the request
// makes them all and calls them itself, all of it stays in the request.
type Next = () => Promise<number>;
type Step = (own: { n: number }, next: Next) => Promise<number>;

const steps: Step[] = [async (own, next) => own.n + await next()];

function wrap(own: { n: number }, next: Next, step: Step): Next {
  return () => step(own, next);
}

function wrapTwice(own: { n: number }, next: Next, step: Step): () => Next {
  return () => () => step(own, next);
}

function after(first: number, next: Next): Next {
  return async () => first + await next();
}

const kept: { n: number }[] = [];

function keeper(make: () => { n: number }): () => void {
  return () => {
    kept.push(make());
  };
}

// The server calls it for each request.
export async function fetch(): Promise<number> {
  const own = { n: 1 };
  let all: Next = async () => own.n;
  for (const step of steps) {
    all = wrap(own, all, step);
  }
  const inner = { n: 2 };
  const twice = wrapTwice(inner, async () => inner.n, async (own, next) => own.n + await next());
  const last: Next = async () => own.n;
  keeper(() => ({ n: 3 }))();
  return await all() + await twice()() + await after(1, last)();
}
