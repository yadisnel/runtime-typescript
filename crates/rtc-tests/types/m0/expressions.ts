const point = { x: 1, y: 2 } as const;
point.x = 3;
const pair = [1, "a"] as const;
const first: 1 = pair[0];
const wrongFirst: 2 = pair[0];
const limits = { min: 0, max: 10 } satisfies { min: number; max: number };
const bad = { min: "0" } satisfies { min: number };
const n = 3 as number;
const s = n as string;
function maybe(v: string | undefined): number {
  return v!.length;
}
const twice = function (k: number): number {
  return k * 2;
};
twice("x");
const shape = {
  side: 2,
  area(): number {
    return this.side * this.side;
  },
};
const area: string = shape.area();
const merged = { ...point, z: 3 };
const z: string = merged.z;
const all = [...[1, 2], 3];
const sum = Math.max(...all);
const [head, ...tail] = all;
const h: string = head;
const t: number[] = tail;
const { x: px, y: py } = { x: 1, y: "b" };
const ys: number = py;
let text = "a";
text += 1;
let count = 0;
count += "b";
interface Box {
  inner?: { value: number };
}
function read(b: Box): number {
  return b.inner?.value ?? 0;
}
function readWrong(b: Box): string {
  return b.inner?.value;
}
export { limits, bad, s, maybe, area, sum, h, t, px, ys, read, readWrong, first, wrongFirst };
