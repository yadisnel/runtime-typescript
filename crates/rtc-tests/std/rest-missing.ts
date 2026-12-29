// A function called through a type with a rest parameter, by a call that passes fewer values than it names: TypeScript lets
// it, and a parameter that takes no `undefined` throws (JD-036).
type Reads = (first: string, ...rest: number[]) => string;

function none(read: Reads): string {
  try {
    return read("x");
  } catch (error) {
    return error instanceof TypeError ? `TypeError ${error.message}` : "another error";
  }
}

export function run(): string {
  return [none((a, b) => `${a}${b}`), none((a) => a), none((a, b?: number) => `${a}${b}`)].join("\n");
}
