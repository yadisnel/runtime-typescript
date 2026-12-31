// What `new` of a class of the library gives, as a type.
const a: InstanceType<typeof Date> = 1;
const b: InstanceType<typeof Map> = 1;
const c: ConstructorParameters<typeof Date> = 1;
const d: InstanceType<typeof Error> = 1;
const e: typeof Date = 1;
const f: InstanceType<typeof Date> = new Date();
const g: InstanceType<typeof URL> = 1;
const h: typeof fetch = 1;
const i: typeof Math.max = 1;
const j: typeof undefined = 1;
type K = typeof L;
const k: K = 1;
class L {}
function m(n: typeof fetch): void {
  n(1, 2, 3);
}
const o: ReturnType<typeof setTimeout> = 1;
const p: Parameters<typeof parseInt> = 1;
export {};
