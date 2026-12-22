export function recursive() {
  let x = <T>(subkey: T) => recursive();
  return x as typeof x & { p };
}
export function gap() { return { a: missing, next: () => gap() }; }
export const n = gap().next();
