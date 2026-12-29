// A call through `?.` on an element of an array that may be absent, for a method of the library with optional
// parameters.
export function run(): string {
  const days = [new Date(0)];
  days[0]?.setUTCFullYear(2000);
  const none = days[1]?.setUTCFullYear(2000, 1, 1);
  return `${days[0]?.getTime()} ${none}`;
}
