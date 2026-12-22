// Patterns read their value from left to right, and a default runs only for `undefined`.
interface Options {
  host: string;
  port?: number;
  tags: string[];
  limits: { low: number; high: number | null };
}

let defaults = 0;

function port(): number {
  defaults++;
  return 80;
}

function show({ host, port: chosen = port(), limits: { low, high } }: Options, [first, second = "?"]: string[]): string {
  return `${host}:${chosen} ${low}-${high} ${first}${second}`;
}

function flags({ on = true, off = false }: { on?: boolean; off?: boolean } = {}): string {
  return `${on}/${off}`;
}

export function run(): string {
  const options: Options = { host: "a", tags: ["x", "y", "z"], limits: { low: 1, high: null } };
  let out = show(options, options.tags);
  out += `;${show({ ...options, port: 8 }, ["q"])} ${defaults}`;
  const [head, , ...tail] = options.tags;
  out += `;${head} ${tail.length} ${tail[0]}`;
  const { host, ...others } = options;
  out += `;${host} ${others.tags.length} ${others.limits.low}`;
  let a: number | undefined = 1;
  let b: number | undefined = 2;
  [a, b] = [b, a];
  out += `;${a}${b}`;
  const target = { x: 0, list: [0, 0] };
  const source: { low: number; high: number | undefined } = { low: 3, high: undefined };
  ({ low: target.x, high: target.list[1] = 5 } = source);
  out += `;${target.x} ${target.list[1]}`;
  const pair: [number, string] = [4, "four"];
  const [n, name] = pair;
  out += `;${n}${name}`;
  let seen = 0;
  const { limits: { low: deep } } = options;
  const read = (): number => seen + deep;
  ({ low: seen } = options.limits);
  out += `;${read()} ${flags()} ${flags({ on: false })}`;
  return out;
}
