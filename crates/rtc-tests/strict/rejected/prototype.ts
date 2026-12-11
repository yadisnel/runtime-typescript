// milestone: M0
const parent = { greet(): string { return "hello"; } };
const child = {};
Object.setPrototypeOf(child, parent);
console.log(Object.keys(child).length);
