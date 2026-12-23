// A type parameter that a condition tells apart from `undefined`, from `null` or from both.
function a<T>(value: T): string { return value === undefined || value === null ? "" : value.toLocaleString(); }
function b<T>(value: T): string { return value == null ? "" : value.toString(); }
function c<T>(value: T): string { return value!.toString(); }
function d<T>(value: T): string { return value.toString(); }
function e<T>(value: T): string { if (value === undefined || value === null) { return ""; } return value.toString(); }
function g<T>(value: T): boolean { return value !== null && value !== undefined && value.hasOwnProperty("a"); }
function h<T>(value: T | undefined): string { return value === undefined ? "" : value.toString(); }
function i<T>(value: T): string { return value ? value.toString() : ""; }
function j<T>(value: T): string { return value?.toString() ?? ""; }
function k<T>(value: T): string { return value !== undefined ? value.toString() : ""; }
function l<T extends string | undefined>(value: T): number { return value === undefined ? 0 : value.length; }
function m<T extends string | null | undefined>(value: T): number { return value === undefined ? 0 : value.length; }
function n<T>(value: T | null): string { return value === null ? "" : value.toString(); }
function o<T>(value: T | null | undefined): T | null { return value === undefined ? null : value; }
function p<T>(value: T): T { if (value !== undefined) { return value; } return value; }
function q<T>(values: readonly T[]): NonNullable<T>[] {
  const out: NonNullable<T>[] = [];
  for (const value of values) { if (value !== undefined && value !== null) { out.push(value); } }
  return out;
}
function r<T>(values: readonly T[]): NonNullable<T>[] {
  const out: NonNullable<T>[] = [];
  for (const value of values) { if (value !== undefined) { out.push(value); } }
  return out;
}
