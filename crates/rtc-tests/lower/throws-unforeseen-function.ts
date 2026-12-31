// @throws: rt_property_type_fail: 
// A property that `in` finds and that holds no function: the call throws.
type Named = { name: string };
type Run = { run: () => number };
const odd = { name: "n", run: 5 };
const seen: Named = odd;
function f(v: Named | Run): number {
  return "run" in v ? v.run() : -1;
}
export function run(): string {
  return `${f(seen)}`;
}
