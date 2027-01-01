// An optional property whose type has `undefined` takes it: the property is there then, with that value.
interface Options {
  any?: unknown;
  text?: string | undefined;
  count?: number | undefined;
}

class Held {
  any?: unknown;
  text?: string | undefined;
}

class Box<T> {
  item?: T;

  put(item: T): void {
    this.item = item;
  }
}

function seen(options: Options): string {
  return `${"any" in options} ${"text" in options} ${"count" in options} ${JSON.stringify(Object.keys(options))}`;
}

function given(any: unknown, text: string | undefined, count: number | undefined): string {
  const options: Options = {};
  const before = seen(options);
  options.any = any;
  options.text = text;
  options.count = count;
  return `${before} | ${seen(options)} ${options.any === any} ${options.text === text} ${options.count === count}`;
}

export function run(): string {
  const held = new Held();
  const values: unknown[] = [undefined, null, 5, "text", run];
  const lines = [given(undefined, undefined, undefined), given(1, "a", 2)];
  for (const value of values) {
    held.any = value;
    lines.push(`${held.any === value} ${"any" in held}`);
  }
  held.text = undefined;
  const texts = new Box<string | undefined>();
  texts.put(undefined);
  lines.push(`${held.text === undefined} ${"item" in texts} ${texts.item === undefined}`);
  return lines.join("\n");
}
