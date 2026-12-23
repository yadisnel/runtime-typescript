// A cast from the read-only type of an object of the language core to its own type.

export function run(): string {
  const array: Readonly<Uint8Array> = new Uint8Array([1, 2]);
  const map: Readonly<Map<string, number>> = new Map([["a", 1]]);
  const date: Readonly<Date> = new Date(5);
  const bytes = array as Uint8Array;
  bytes[0] = 7;
  return `${array[0]} ${(map as Map<string, number>).size} ${(date as Date).getTime()}`;
}
