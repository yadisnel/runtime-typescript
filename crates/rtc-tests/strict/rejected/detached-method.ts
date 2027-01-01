// milestone: M0
const bytes = new Uint8Array([1, 2, 3]);
console.log([].slice.call(bytes, 1).length);

const { resolve } = Promise;
console.log(typeof resolve);
