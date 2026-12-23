// What is known of a utility type over a type parameter, and what it takes.
interface Shape {
  id: number;
  title: string;
}

function parts<T extends Shape>(whole: T, some: Partial<T>, frozen: Readonly<T>, all: Required<T>): void {
  const known: number | undefined = some.id;
  const one: Partial<T> = whole;
  const two: Readonly<T> = whole;
  const three: T = frozen;
  const four: Partial<T> = {};
  const missing: T = some;
  const asked: Required<T> = whole;
  const loose: Partial<T> = all;
  const wrong: string = frozen.id;
  void [known, one, two, three, four, missing, asked, loose, wrong];
}

function chosen<T extends Shape, K extends keyof T>(
  picked: Pick<T, "id">,
  open: Pick<T, K>,
  left: Omit<T, "id">,
  kept: Pick<T, Exclude<keyof T, "id">>,
  other: Pick<T, Exclude<K, "id">>,
  table: Record<K | "extra", string>,
): void {
  picked.id.toFixed();
  picked.title;
  open.id;
  left.title.length;
  left.id;
  kept.title.length;
  kept.id;
  other.title;
  table.extra.length;
  table.id;
}

function sides<T extends Shape, U extends { title: string; size: number }>(
  both: Pick<T & U, keyof (T & U)>,
  either: Pick<T | U, keyof (T | U)>,
): void {
  both.id.toFixed();
  both.size.toFixed();
  either.title.length;
  either.id;
}

function filtered<T extends string | null>(some: Exclude<T, null>, text: Extract<T, string>): void {
  const one: string = some;
  const two: T = some;
  const three: string = text;
  const four: null = some;
  const five: Exclude<T, null> = two;
  void [one, two, three, four, five];
}

function texts<K extends string>(key: K): Uppercase<K> {
  const upper = key.toUpperCase() as Uppercase<K>;
  const wide: string = upper;
  const narrow: K = upper;
  void [wide, narrow];
  return key;
}

function calls<F extends (first: string, second: number) => void>(run: F, ...given: Parameters<F>): void {
  const [first, second] = given;
  first.length;
  second.length;
  given.map((one) => one);
  const none: null = given;
  run(...given);
  void none;
}

function summed<T extends Record<K, number>, K extends string>(from: T, key: K): number {
  const found: string = from[key];
  return from[key] + found.length;
}

type Without<T, U> = T extends U ? never : T;
function own<T extends Shape, K extends keyof T>(
  known: { [P in Without<keyof T, "id">]: T[P] },
  open: { [P in Without<K, "id">]: T[P] },
): void {
  known.title.length;
  known.id;
  open.title;
}

void [parts, chosen, sides, filtered, texts, calls, summed, own];
