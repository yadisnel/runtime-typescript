// milestone: M0
function describe(value: boolean | number | string | bigint | null | undefined): string {
  return `${typeof value}:${String(value)}`;
}

function fail(message: string): never {
  throw new Error(message);
}

function main(): void {
  console.log(describe(true));
  console.log(describe(42));
  console.log(describe(0.5));
  console.log(describe("text"));
  console.log(describe(9007199254740993n));
  console.log(describe(null));
  console.log(describe(undefined));
  const nothing: void = undefined;
  console.log(nothing === undefined);
  try {
    fail("never returns");
  } catch (e) {
    console.log(e instanceof Error ? e.message : "other");
  }
}

main();
