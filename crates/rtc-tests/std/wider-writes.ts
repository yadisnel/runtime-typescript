// A write through a wider type is seen in the object, which was made with a narrower one; a value that the object has no
// room for throws (JD-035, JD-046, JD-081). Node stores it, so those lines say `ERR_BAD_CAST` here.
interface Narrow {
  xs: number[];
  pair: [string, number];
  later: Promise<number>;
  maybe?: [string, number];
}
interface Wide {
  xs: (string | number)[];
  pair: [string | number, unknown];
  later: Promise<unknown>;
  maybe?: [string | number, unknown];
}

function made(): Narrow {
  return { xs: [1], pair: ["a", 1], later: Promise.resolve(1), maybe: ["m", 2] };
}
function tried(act: () => void): string {
  try {
    act();
    return "stored";
  } catch (error) {
    return error instanceof TypeError && "code" in error ? String(error.code) : "other";
  }
}
function text(of: Narrow): string {
  return `${of.xs.join()} ${[...of.pair].join()} ${of.maybe === undefined ? "none" : [...of.maybe].join()}`;
}
function fits(wide: Wide): void {
  wide.xs.push(2);
  wide.xs[0] = 5;
  wide.pair[0] = "b";
  wide.pair[1] = 6;
  if (wide.maybe !== undefined) {
    [wide.maybe[0], wide.maybe[1]] = ["n", 7];
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const first = made();
  fits(first);
  lines.push(text(first));

  const second = made();
  const wide: Wide = second;
  const [xs, pair, maybe] = [wide.xs, wide.pair, wide.maybe];
  wide.xs = xs;
  wide.pair = pair;
  if (maybe !== undefined) {
    wide.maybe = maybe;
  }
  wide.later = second.later;
  lines.push(`${text(second)} ${wide.xs === second.xs} ${wide.pair === second.pair} ${await second.later}`);

  const third = made();
  const open: Wide = third;
  lines.push(tried(() => open.xs.push("s")));
  lines.push(tried(() => (open.xs[0] = "s")));
  lines.push(tried(() => (open.pair[0] = 1)));
  lines.push(tried(() => (open.pair[1] = "s")));
  lines.push(tried(() => (open.xs = ["s", 1])));
  lines.push(tried(() => (open.pair = ["a", 1])));
  lines.push(tried(() => (open.later = Promise.resolve("s"))));
  lines.push(text(third));
  return lines.join("\n");
}
