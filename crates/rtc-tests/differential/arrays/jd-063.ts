// divergence: JD-063
// A tuple keeps its size.

const pair: [number, number] = [1, 2];
pair.push(3);
console.log(pair.length);
