// An argument that is `undefined` where the parameter is optional.
function outcome(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof Error ? error.name : "no error";
  }
}

export function run(): string {
  const spliced = [1, 2, 3];
  const buffer = new ArrayBuffer(4, { maxByteLength: 8 });
  buffer.resize(undefined);
  const bytes = new Uint8Array(4);
  bytes.set({ length: 2, 0: 7, 1: 17 }, 1);
  return [
    [1, 2, 1].lastIndexOf(2, undefined),
    [2, 2, 1].lastIndexOf(2, undefined),
    [1, 2, 1].lastIndexOf(1),
    spliced.splice(1, undefined).length,
    spliced.join(),
    [1, 2, 3].toSpliced(1, undefined).join(),
    [10, 9, 1].sort(undefined).join(),
    [10, 9, 1].toSorted(undefined).join(),
    [10, 9, 1].sort((a, b) => a - b).join(),
    buffer.byteLength,
    bytes.join(),
    outcome(() => String(bytes.set({ length: 5 }))),
    outcome(() => String(Array.from({ length: 2 ** 53 }).length)),
    outcome(() => String(new Uint8Array({ length: 2 ** 53 }).length)),
  ].join("\n");
}
