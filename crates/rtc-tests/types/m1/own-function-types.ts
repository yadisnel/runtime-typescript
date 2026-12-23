// The body of a function kept in a variable reads what the function itself says it returns.
const top = (t: number): number => { const n: string = top(t); return n.length; };
const plain = (t: number) => { const n: string = plain(t); return 1; };
export function run(): number {
  const inner = (t: number): number => { const n: string = inner(t); return n.length; };
  const typed: (t: number) => number = (t) => { const n: string = typed(t); return n.length; };
  const old = function (t: number): number { const n: string = old(t); return n.length; };
  const box = { go: (t: number): number => { const n: string = box.go(t); return n.length; } };
  let later = (t: number): number => { const n: string = later(t); return n.length; };
  const asy = async (t: number): Promise<number> => { const n: string = await asy(t); return n.length; };
  const gen = <T>(t: T): T => { const n: string = gen(1); return t; };
  const two = (t: number): number => { const f = () => { const n: string = two(t); return n; }; return 1; };
  const listed = [(t: number): number => { const n: string = listed; return 1; }];
  return inner(1);
}
class C { static readonly f = (t: number): number => { const n: string = C.f(t); return 1; }; g = (t: number): number => { const n: string = this.g(t); return 1; }; }
