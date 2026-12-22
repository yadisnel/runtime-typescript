// A compound assignment reads what its target is narrowed to, and an initializer narrows a variable of a union type.
function sums(either: number | string, maybe: number | undefined, o: { n: number | string; m?: number | undefined }) {
  let x: number | string = 1;
  x += 2;
  const a: number = x;
  x += "s";
  const b: string = x;
  let u: number | undefined = 1;
  u += 1;
  u *= 2;
  const c: number = u;
  if (typeof either === "number") {
    either += 1;
    const d: number = either;
    either = `${d}`;
  }
  if (maybe !== undefined) {
    maybe -= 1;
    maybe++;
    const e: number = maybe;
    x = e;
  }
  if (typeof o.n === "number") {
    o.n += 1;
    const f: number = o.n;
    x = f;
  }
  maybe ??= 3;
  const g: number = maybe;
  let s: string | null = null;
  s ??= "a";
  const h: string = s;
  s &&= "b";
  const i: string = s;
  s ||= "c";
  const j: string = s;
  return [a, b, c, g, h, i, j, x, either];
}
function wrong(either: number | string, maybe: number | undefined, o: { n: number | string }) {
  maybe += 1;
  let x: number | string = 1;
  x += 2;
  const a: string = x;
  let y: number = 1;
  y += "s";
  let z: 1 | 2 = 1;
  z += 1;
  return [a, y, z];
}
export { sums, wrong };
