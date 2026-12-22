// A call statement of a function declared to return `never` ends the flow, as a `throw` does.
function fail(message: string): never {
  throw new Error(message);
}
interface Stops { stop(): never; pause(): void }
declare const machine: Stops;
declare const quit: () => never;
const quiet = () => {
  throw new Error("quiet");
};

export function read(token: string | undefined): string {
  if (token === undefined) fail("no token");
  return token;
}
export function member(token: string | undefined): string {
  if (token === undefined) {
    machine.stop();
  }
  return token;
}
export function value(token: string | undefined): string {
  if (token === undefined) quit();
  return token;
}
export function all(kind: "a" | "b"): number {
  switch (kind) {
    case "a":
      return 1;
    default:
      fail(kind);
  }
}
export function end(): number {
  fail("always");
}
export function either(n: number): number {
  let result: number;
  if (n > 0) result = n;
  else fail("negative");
  return result;
}
export function caught(text: string): number {
  let length: number;
  try {
    length = text.length;
  } catch {
    fail("no length");
  }
  return length;
}
// Without the type written, or when the call returns, the flow goes on.
export function unwritten(token: string | undefined): string {
  if (token === undefined) quiet();
  return token;
}
export function paused(token: string | undefined): string {
  if (token === undefined) machine.pause();
  return token;
}
export function used(token: string | undefined): string {
  if (token === undefined) void fail("a value");
  return token;
}
export function optional(token: string | undefined, maybe?: Stops): string {
  if (token === undefined) maybe?.stop();
  return token;
}
