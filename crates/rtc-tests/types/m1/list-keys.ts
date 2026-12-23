// `T[K]` where `K` is any key of a list: an element, its length or a method, so it fits none of them alone.
type Each<T extends readonly unknown[]> = { [K in keyof T]: string };

export function text<T extends readonly string[], K extends keyof T>(given: T[K]): string {
  return given;
}
export function anything<T extends readonly string[], K extends keyof T>(given: T[K]): unknown {
  return given;
}
export function either<T extends readonly string[], K extends keyof T>(list: T, key: K): T[K] {
  return list[key];
}
export function element<T extends string[], K extends keyof T>(list: T, key: K): void {
  list[key] = "no";
}
export function each<T extends readonly unknown[]>(given: T): Each<T> {
  return given;
}
export function same<T extends readonly string[]>(given: T): { [K in keyof T]: T[K] } {
  return given;
}
export function wider<T extends readonly string[]>(given: T): { [K in keyof T]: T[K] | number } {
  return given;
}
export function known<T extends readonly string[]>(given: T): string | undefined {
  return given[0];
}
