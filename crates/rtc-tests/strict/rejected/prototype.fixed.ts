// milestone: M0
const parent = { greet(): string { return "hello"; } };
const child = { parent };
console.log(child.parent.greet());
console.log(Object.isFrozen(child));
