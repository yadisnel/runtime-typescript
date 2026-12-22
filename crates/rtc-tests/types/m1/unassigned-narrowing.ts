let value: string | number;
if (typeof value === "string") {
  console.log(value);
} else {
  console.log(value);
}
let given: string | undefined;
console.log(given);
let looped: string;
for (looped of ["a"]) {
  console.log(looped);
}
console.log(looped);
let first: number;
let others: { b: string };
for ({ a: first, ...others } of [{ a: 1, b: "b" }]) {
  console.log(first, others.b);
}
function tries(flag: boolean): number {
  let result: number;
  try {
    result = 1;
  } catch {
    throw new Error("no");
  }
  let other: number;
  if (flag) {
    other = 1;
  }
  return result + other;
}
export { tries };
