// milestone: M0
const secret = Symbol("secret");
const box = { [secret]: 1 };
console.log(box[secret]);
