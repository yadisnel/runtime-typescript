// milestone: M1
function describe(value: unknown): string {
  if (typeof value === "string") {
    return `string of ${value.length}`;
  }
  if (typeof value === "number") {
    return `number ${value.toFixed(1)}`;
  }
  if (Array.isArray(value)) {
    return `array of ${value.length}`;
  }
  if (value instanceof Error) {
    return `error ${value.message}`;
  }
  return "something else";
}

function forward(value: unknown): string {
  return describe(value);
}

function main(): void {
  for (const v of ["abc", 2, [1, 2, 3], new Error("bad"), null]) {
    console.log(forward(v));
  }
}

main();
