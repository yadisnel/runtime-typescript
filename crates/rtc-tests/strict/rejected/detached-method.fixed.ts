// milestone: M0
const bytes = new Uint8Array([1, 2, 3]);
console.log(Array.from(bytes).slice(1).length);

const resolve = (value: number): Promise<number> => Promise.resolve(value);
console.log(typeof resolve);
