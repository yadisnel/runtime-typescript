function named(n: number): number {
  return n;
}

function shown(value: unknown): string {
  return `${value}`;
}

export function run(): string {
  const either: string | (() => void) = shown(1) === "1" ? (): void => {} : "text";
  return [`${named}`, shown(named), String(either), shown("a"), shown(null)].join("\n");
}
