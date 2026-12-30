// @filename: main.ts
let outer;
outer = 1;
export function adds(): void {
  outer += 1;
}
let once;
once = 1;
export function steps(): void {
  once++;
}
let loose;
loose = 1;
export function loops(rows: number[]): string {
  for (const row of rows) {
    loose = row;
    const held: string = loose;
  }
  return loose;
}
let chosen;
chosen = 1;
export function branches(flag: boolean): string {
  if (flag) {
    chosen = 2;
  }
  return chosen;
}
let maybe;
maybe = 1;
export function operands(flag: boolean): string {
  flag && (maybe = 2);
  return maybe;
}
let both;
both = 1;
export function either(flag: boolean): string {
  const kept = flag ? (both = 2) : (both = 3);
  return both;
}
let tried;
tried = 1;
export function attempts(): string {
  try {
    tried = 2;
  } catch {
    return "";
  }
  return tried;
}
let picked;
picked = 1;
export function picks(n: number): string {
  switch (n) {
    case 1:
      picked = 2;
      break;
    default:
  }
  return picked;
}
let whole;
whole = 1;
export function always(flag: boolean): string {
  if (flag) {
    whole = 2;
  } else {
    whole = 3;
  }
  return whole;
}
