// A guard whose type parameter only its predicate names takes it from the arguments the call writes.

interface User {
  name: string;
  age: number;
}

declare function is<T>(value: unknown): value is T;
declare function assertIs<T>(value: unknown): asserts value is T;
declare function isEither<A, B>(value: unknown): value is A | B;
declare function isOr<T, Other = null>(value: unknown): value is T | Other;

export function named(value: unknown): string {
  return is<User>(value) ? value.name : "";
}

export function misread(value: unknown): number {
  return is<User>(value) ? value.name : 0;
}

export function asserted(value: unknown): number {
  assertIs<User>(value);
  return value.age;
}

export function either(value: unknown): string {
  if (isEither<string, number>(value)) {
    const wrong: string = value;
    return wrong;
  }
  return "";
}

export function defaulted(value: unknown): number {
  if (isOr<number>(value)) {
    return value;
  }
  return 0;
}

export function rest(value: string | number): number {
  if (is<string>(value)) {
    return value;
  }
  return value;
}

export function passed<T>(value: unknown): T | null {
  return is<T>(value) ? value : null;
}

export function without(value: unknown): string {
  return is(value) ? value.name : "";
}
