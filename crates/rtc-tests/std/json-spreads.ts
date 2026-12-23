// A spread copies the optional properties of an object that `JSON.parse` made, and leaves out those it lacks.

interface Options {
  status?: number;
  text?: string | null;
  isOpen?: boolean;
}

function isOptions(value: unknown): value is Options {
  return typeof value === "object" && value !== null;
}

function named(options: Options): string {
  const copy = { ...options, name: "a" };
  const { status, ...rest } = copy;
  return `${JSON.stringify(copy)} ${status ?? "none"} ${JSON.stringify(rest)}`;
}

export function run(): string {
  const lines = [named({ status: 1 }), named({ text: null, isOpen: false }), named({})];
  for (const text of ['{"status":2,"isOpen":true}', '{"text":null}', '{"text":"t"}', "{}"]) {
    const value: unknown = JSON.parse(text);
    lines.push(isOptions(value) ? named(value) : "another");
  }
  return lines.join("\n");
}
