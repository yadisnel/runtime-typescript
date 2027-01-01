// A spread of a choice between literals: what a literal took from the one beside it is not copied.

interface Plain {
  y?: number;
}
const yes = (n: number): boolean => n > 0;
const text = (n: number): string => n > 0 ? "a" : "";
const plain = (n: number): Plain => (n > 0 ? { y: n } : {});
const out: string[] = [];
const show = (o: object): void => {
  out.push(`${JSON.stringify(o)} ${Object.keys(o).join()}`);
};

function turn(n: number): void {
  show({ x: 1, ...(yes(n) ? { y: 1 } : {}) });
  show({ x: 1, ...(text(n) ? { y: 1 } : {}) });
  show({ ...(yes(n) ? { y: 1 } : {}), x: 1 });
  show({ x: 1, ...(yes(n) ? { y: 1 } : undefined) });
  show({ x: 1, ...(yes(n) && { y: 1 }) });
  show({ x: 1, ...(yes(n) ? { y: 1 } : { z: "q" }) });
  show({ x: 1, ...(yes(n) ? { y: 1, z: "a" } : { z: "q" }) });
  show({ y: 2, ...(yes(n) ? { y: 1 } : {}) });
  show({ y: "t", ...(yes(n) ? { y: 1 } : {}) });
  show({ ...(yes(n) ? { y: 1 } : {}), ...(yes(1 - n) ? { y: "s", w: [n] } : {}) });
  show({ x: 1, ...(yes(n) ? { y: { z: [1] } } : {}), ...(yes(1 - n) ? { w: null } : {}) });
  show({ x: 1, ...(yes(n) ? { y: undefined } : { q: undefined }) });
  show({ x: 1, ...plain(n), ...(yes(n) ? plain(1 - n) : {}) });
  const o = { x: 1, ...(yes(n) ? { y: 1, f: (): number => n } : {}) };
  out.push([o.y, o.f?.(), "y" in o, o.y === undefined].map(String).join());
  const again = { ...o, k: 1 };
  show(again);
  const { x, ...rest } = o;
  show(rest);
  out.push(String(x));
  const list = [{ a: 1 }, { b: "b" }, {}].map((one) => ({ ...one, n }));
  show(list);
  const picked = yes(n) ? { a: 1 } : { b: 2 };
  show({ ...picked });
  show({ ...picked, a: "z" });
  const deep = { ...(yes(n) ? (text(0) ? { a: 1 } : { b: 2n.toString() }) : { c: true }) };
  show(deep);
  const or = { ...(yes(n) && { a: n } || {}) };
  show(or);
}

interface Form {
  name: string;
  email: string;
}
function changed(form: Form, field: keyof Form, value: string): Form {
  const next = { ...form };
  next[field] = value;
  return next;
}

export function run(): string {
  turn(0);
  turn(1);
  show(changed({ name: "a", email: "b" }, "email", "c"));
  return out.join("\n");
}
