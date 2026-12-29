interface Box {
  size: number;
}

declare function isBox(value: unknown): value is Box;

export function narrowed(value: unknown): Box | null {
  const isGood = isBox(value) && value.size > 1;
  return isGood ? value : null;
}

export function assigned(value: unknown, other: unknown): Box | null {
  const isGood = isBox(value) && value.size > 1;
  value = other;
  return isGood ? value : null;
}
