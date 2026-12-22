// The names of the language that are neither a class nor a collection.
export const whole: string = Number.isInteger(1);
export const most: string = Number.MAX_SAFE_INTEGER;
export const number: string = Number("1");
export const truth: string = Boolean(1);
export const points: number = String.fromCodePoint(97);
export const raw: number = String.raw`a${1}`;
export const big: number = BigInt(1);
export const wrapped: bigint = BigInt.asIntN(64, 1);

export const written: number = JSON.stringify({ a: 1 });
JSON.stringify({ a: 1 }, null, true);

export const parsed: string = parseInt("1", "a");
export const real: string = parseFloat("1");
export const finite: string = isFinite(1) || isNaN(1);
export const path: number = encodeURIComponent("a") + decodeURIComponent("b") + encodeURI("c") + decodeURI("d");

export const keys: number = Object.keys({ a: 1 });
export const all: string[] = Object.values({ a: 1, b: 2 });
export const pairs: string = Object.entries({ a: 1 });
const frozen = Object.freeze({ a: 1 });
frozen.a = 2;
export const own: number = Object.hasOwn(frozen, "a");
export const same: number = Object.is(1, 2);

type Key = PropertyKey;
export const key: Key = true;
const weak = new WeakRef({ a: 1 });
export const held: string = weak.deref()?.a;
const registry = new FinalizationRegistry((name: string) => name.length);
registry.register({}, 1);

export function traced<This, Args extends unknown[], Result>(
  method: (this: This, ...args: Args) => Result,
  context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => Result>,
): number {
  const kind: "field" = context.kind;
  return context.name;
}

export const buffer: ArrayBufferLike = 1;
export const view: number = new DataView(new ArrayBuffer(8)).getInt8("0");
