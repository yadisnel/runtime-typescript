// divergence: JD-007
// `new Array(n)` has holes.

const list = new Array<number>(3);
console.log(list.length);
