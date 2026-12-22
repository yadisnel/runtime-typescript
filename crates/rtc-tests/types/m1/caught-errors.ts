// `instanceof` with an error class of the library gives a caught value the type of that class.
export function shown(run: () => void): string {
  try {
    run();
    return "";
  } catch (error) {
    if (error instanceof RangeError) {
      const range: null = error;
    }
    if (error instanceof Error) {
      const kept: null = error;
      return error.massage;
    }
    return error.message;
  }
}
export function either(value: string | TypeError): string {
  return value instanceof Error ? value.message : value.trim();
}
export function narrow(value: Error): null {
  return value instanceof TypeError ? value : null;
}
class First {
  constructor(readonly name: string) {}
}
class Second {
  constructor(readonly name: string) {}
}
class Third extends First {}
export function twins(value: First | Second, shape: First | { name: string }, wide: First): void {
  const a: null = value instanceof First ? value : null;
  const b: null = value instanceof First ? null : value;
  const c: null = shape instanceof First ? null : shape;
  const d: null = wide instanceof Third ? null : wide;
  const e: null = wide instanceof Third ? wide : null;
}
