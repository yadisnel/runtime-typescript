// Thrown: the use at the catch decides. The first error is only read, the second is kept.
class Missing extends Error {
  constructor(readonly key: string) {
    super("missing");
  }
}
class Broken extends Error {}
const seen: unknown[] = [];
function find(key: string): number {
  if (key.length > 3) {
    throw new Missing(key);
  }
  return key.length;
}
function check(n: number): void {
  if (n > 2) {
    throw new Broken("large");
  }
}
// The server calls it for each request.
export function fetch(): number {
  let result = 0;
  try {
    result = find("abcd");
  } catch (error) {
    result = error instanceof Missing ? 1 : 2;
  }
  try {
    check(result);
  } catch (error) {
    seen.push(error);
  }
  return result;
}
