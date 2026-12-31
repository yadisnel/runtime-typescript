// The classes and the functions of the global scope say their `name` and their `length`.
const table = Uint8Array;

function names(): string {
  return [
    Uint8Array.name,
    BigInt64Array.name,
    Float64Array.name,
    Map.name,
    Date.name,
    Promise.name,
    Array.name,
    Object.name,
    RangeError.name,
    parseInt.name,
    table.name,
  ].join();
}

function lengths(): string {
  return [Uint8Array.length, Map.length, Date.length, RegExp.length, Array.length, parseInt.length, table.length].join();
}

export function run(): string {
  return `${names()}\n${lengths()}`;
}
