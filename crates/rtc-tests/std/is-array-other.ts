// JD-073: TypeScript says that the array is a `string[]`, and it is the `number[]` that the `Iterable` took.

function first(value: string[] | Iterable<number>): string {
  return Array.isArray(value) ? value[0] ?? "none" : "no array";
}

export function run(): string {
  try {
    return first([7]);
  } catch (error) {
    return error instanceof TypeError ? `${error.code ?? "none"}: ${error.message}` : "another";
  }
}
