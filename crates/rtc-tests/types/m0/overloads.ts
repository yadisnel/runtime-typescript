function pick(a: number): number;
function pick(a: string): string;
function pick(a: number | string): number | string {
  return a;
}
const n: number = pick(1);
const s: string = pick("a");
const b = pick(true);
export { n, s, b };
