// TypeScript forms the printer prints with comments and with every option.
function g(this: Window, ...rest: number[]): asserts rest is number[] {}
const v = <const>["a"];
const w = obj! as unknown as string;
const z = f<string>;
let u: typeof import("./mod", { with: { "resolution-mode": "import" } });
type A = `prefix${string}suffix`;
type B<in out T> = T extends [infer U extends string] ? U : never;
abstract class D<const T> {
  declare readonly x: number;
  protected abstract m?(): void;
  static { }
  accessor y = 1;
  constructor(private readonly a: string, public b?: number) {
    super();
  }
}
enum E { A = 1, B = A << 1, "c" = 3 }
declare module "m" { export = x; }
namespace N.M { export import X = N; }
export type { A as AA };
import type * as ns from "./ns";
let x2 = y satisfies Z;
for (using r of rs) {}
await using q = h();
