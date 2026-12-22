// The context of the functions a generator returns or yields, of those a function called at once gives, and of the value
// of a logical assignment.
type F = (x: string) => number;
function* a(): IterableIterator<F, F> { return x => x.length; }
function* b(): Generator<Generator<F>> { yield function* () { yield x => x.length; }(); }
function* c(): Generator<F, F> { return yield* (function* () { yield x => x.length; return x => x.length; })(); }
const d: F = (() => x => x.length)();
const e: F = (function () { return x => x.length; })();
type U = () => (number | Generator<string, F, undefined>);
const g: U = function* () { return (n) => n.length; };
type V = () => (number | Generator<F, void, undefined>);
const h: V = function* () { yield (n) => n.length; };
const i: () => Generator<string, F> = function* () { return (n) => n.length; };
const j: () => Generator<string, "a" | "b"> = function* () { return "a"; };
const k: () => AsyncGenerator<string, F> = async function* () { return (n) => n.length; };
const l: () => Generator<string, F> = function* () { return (n) => n.foo; };
const m: () => IterableIterator<string> = function* () { return (n) => n; };
function n(f?: F) { f ??= (x => x.length); f ||= x => x.foo; f &&= (f.toString(), x => x.length); return f; }
function o(f: { g?: F }) { f.g ??= x => x.length; f.g &&= x => f.g.length; return f; }
function p(s: "a" | "b" | undefined) { s ??= "a"; s ||= "b"; return s; }
