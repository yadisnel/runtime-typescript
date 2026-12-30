// The rest of a function whose parameters are those of another one, kept for the functions that it makes.
function kept<A extends (string | number | boolean)[], R>(f: (...args: A) => R): (...args: A) => () => R {
  return (...args) => () => f(...args);
}

function later<A extends (string | number | boolean)[], R>(
  f: (...args: A) => R,
  count?: (...args: A) => number,
): (...args: A) => Promise<string> {
  return async (...args) => {
    const source = { make: async () => await f(...args) };
    return `${await source.make()} ${count === undefined ? args.length : count(...args)}`;
  };
}

export async function run(): Promise<string> {
  const two = kept((text: string, n: number) => `${text} ${n}`);
  const none = kept(() => "nothing");
  const slow = later((text: string, n: number) => `${text} ${n}`, (text, n) => text.length + n);
  const one = later((flag: boolean) => (flag ? "yes" : "no"));
  return [two("a", 1)(), none()(), await slow("abc", 2), await one(true)].join(", ");
}
