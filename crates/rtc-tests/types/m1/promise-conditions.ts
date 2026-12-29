export function a<T>(value: T): number {
  return value ? 1 : 0;
}
export function b<T extends Promise<number>>(value: T): number {
  return value ? 1 : 0;
}
export function c(value: Promise<number> | number): number {
  return value ? 1 : 0;
}
export function d(value: Promise<number> | Promise<string>): number {
  return value ? 1 : 0;
}
export function e<T>(value: T | Promise<T>): number {
  return value ? 1 : 0;
}
export function f<T>(value: Promise<T>): number {
  return value ? 1 : 0;
}
