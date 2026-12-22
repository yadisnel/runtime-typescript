declare const it: Iterator<number>;
for (const x of it) { x; }
declare const ai: AsyncIterator<number>;
async function f() { for await (const x of ai) { x; } }
class Own { next(): Promise<{ value: number; done: boolean }> { return Promise.resolve({ value: 1, done: false }); } [Symbol.asyncIterator]() { return this; } }
async function g() { for await (const x of new Own()) { const s: string = x; } }
export {};
declare const ais: AsyncIterable<number>;
for (const x of ais) { x; }
for (const x of new Own()) { x; }
declare const either: AsyncIterable<number> | number[];
async function h() { for await (const x of either) { x; } for await (const x of 1) { x; } }
async function* gen() { yield 1; }
for (const x of gen()) { x; }
const spread = [...ais];
const [first] = gen();
const spread2 = [...1];
const spread3 = [...{ a: 1 }];
function take(...all: number[]) { all.length; }
take(...1);
take(...ais);
const nothing: number[] | undefined = Math.random() > 0.5 ? [1] : undefined;
take(...nothing);
const spread4 = [...nothing];
async function* outer() { yield* ais; yield* 1; }
function* inner() { yield* ais; }
