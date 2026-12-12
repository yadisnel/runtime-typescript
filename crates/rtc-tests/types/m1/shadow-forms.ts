function shadowed(undefined: number): number {
  return undefined + 1;
}
function* typed(): Generator<number, void, string> {
  const received = yield 1;
  const length: number = received;
}
function untypedLet(): void {
  let later;
  later = 1;
}
class BigKeys {
  1n(): void;
}
function maybeShadowed(undefined: number | undefined): number {
  return undefined + 1;
}
function withDefault<A, B = string>(value: A): A {
  return value;
}
const tooMany = withDefault<number, string, boolean>(1);
export { maybeShadowed, tooMany };
export { shadowed, typed, untypedLet, BigKeys };
