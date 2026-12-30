// The generic functions of the global scope as values (019 FR-017): where a parameter may be left out or `null`, and
// where no call gives them their type arguments.

const shown: (value: number) => string = String;

function applied(value: string, change?: ((value: string) => number) | null): number {
  return change ? change(value) : -1;
}

function pick(asText: boolean): (value: unknown) => string | number {
  return asText ? String : Number;
}

export function run(): string {
  const wrapped: unknown = "text";
  return [
    shown(4),
    applied("7", Number),
    applied("7"),
    pick(true)(5) === "5",
    pick(false)("5"),
    [1, 0, 2].filter(Boolean).map(String).join("+"),
    wrapped instanceof String,
    Number.MAX_SAFE_INTEGER,
    String.fromCharCode(97),
  ]
    .map(String)
    .join("\n");
}
