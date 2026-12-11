// milestone: M0
const value: unknown = JSON.parse("3");
const n = typeof value === "number" ? value : 0;
console.log(n + 1);
