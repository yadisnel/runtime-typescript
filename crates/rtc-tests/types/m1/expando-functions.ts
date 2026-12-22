function plain(): void {}
plain.count = 1;
plain.count += 1;
plain.label = "a";
plain["quoted"] = true;
const name = "named";
plain[name] = "b";
const total: number = plain.count + plain.label.length;
const wrong: string = plain.count;
const quoted: boolean = plain.quoted;
const missing = plain.absent;
const arrow = (x: number) => x;
arrow.unit = "m";
const unit: string = arrow.unit;
let loose = () => 1;
loose.extra = 1;
const annotated: { (): boolean; kind: "a" } = () => true;
annotated.kind = "a";
const partial: { (): boolean; kind: "a"; more: number } = () => true;
partial.kind = "a";
function outer() {
  function inner() {}
  inner.depth = 1;
  plain.inside = 1;
  return inner;
}
const depth: number = outer().depth;
if ((plain.empty = [])) {
  plain.nested = { a: 1 };
}
export default function exported() {
  return 1;
}
exported.tag = "x";
const tag = exported.tag;
export { total, wrong, quoted, missing, unit, loose, annotated, partial, depth, tag };
