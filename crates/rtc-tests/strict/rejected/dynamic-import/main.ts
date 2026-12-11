// milestone: M1
const path = "./greet";
const loaded: { greet: () => string } = await import(path);
console.log(loaded.greet());
