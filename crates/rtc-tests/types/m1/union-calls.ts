interface Text {
  check(value: unknown): value is string;
  size(value: string): number;
}
interface Flag {
  check(value: unknown): value is boolean;
  size(value: string): string;
}

export function predicates(either: Text | Flag, value: unknown): string | boolean {
  if (either.check(value)) {
    return value;
  }
  return "";
}

export function results(either: Text | Flag): string {
  const size = either.size("a");
  return size;
}

function nothing(): void {}

export function voidTest(): number {
  if (nothing()) {
    return 1;
  }
  const flag: {} = true;
  const big: {} = 1n;
  return flag && big ? 2 : 0;
}
