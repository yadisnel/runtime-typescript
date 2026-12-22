// `T[K]` and `keyof T` of a type parameter are types of their own: they are read as what the constraints give, and take
// what every property they may name takes.
interface Point { x: number; y: string; }
export function a<T>(o: T, k: keyof T): number { return o[k]; }
export function b<T, K extends keyof T>(o: T, k: K): T[K] { const v: T[K] = o[k]; o[k] = v; o[k] = 1; return o[k]; }
export function c<K extends keyof Point>(p: Point, k: K): number { p[k] = p[k]; const s: string | number = p[k]; void s; return p[k]; }
export function d<T extends Point, K extends keyof T>(p: T, k: K): Point[K & keyof Point] { return p.x; }
export function e<T extends { list: string[] }>(p: T, v: T["list"]): string { p.list = v; v.push("a"); v.push(1); return v.join(); }
export function f<T extends Point, K extends "x" | "y">(p: T, k: K, w: T[K]): string { if (typeof w === "string") { return w; } return w; }
export function g<T, K extends keyof T>(o: T, k: K, other: T[keyof T], same: T[K]): void { other = same; same = other; }
declare function get<T, K extends keyof T>(o: T, k: K): T[K];
const pt: Point = { x: 1, y: "" };
export const n: number = get(pt, "x");
export const m: number = get(pt, "y");
declare function set<T, K extends keyof T>(o: T, k: K, v: T[K]): void;
set(pt, "x", 1); set(pt, "x", "a"); set(pt, "z", 1);
export function h<K extends keyof Point>(p: Point, k: K): string { return get(p, k); }
export function i<T extends Record<K, () => string>, K extends string>(o: T, k: K): number { return o[k](); }
export function j<T extends object>(o: T): void { for (const k in o) { const v: T[keyof T] = o[k]; const s: string = k; const n: number = k; void [v, s, n]; } }
export function written<K extends keyof Point>(p: Point, k: K): void { p[k] = 1; }
export function k1<T extends Point>(keys: keyof T): keyof T { const a: keyof T = "x"; const b: keyof T = "w"; const c: keyof Point = keys; void [a, b, c]; return keys; }

interface IReader<T> { content: T; }
type Reader<T> = { get: <K extends keyof T>(prop: K) => T[K]; };
declare class Parent<M> { getData(): Reader<M>; }
export class Foo<C> extends Parent<IReader<C>> {
  getContent(): C {
    const g: number = this.getData().get;
    return this.getData().get('content');
  }
}
export class Bar<C, T extends IReader<C>> extends Parent<T> {
  getContent(): C {
    const g: number = this.getData().get;
    return this.getData().get('content');
  }
}
type Wrong<T, K> = T[K];
type Right<T, K extends keyof T> = T[K];
type Listed<T extends { list: string[] }> = T["list"][number];
type Missing<T extends { list: string[] }> = T["other"];
export const right: Right<Point, "x"> = "a";
export const listed: Listed<{ list: string[] }> = 1;
export type All = [Wrong<Point, "x">, Missing<{ list: string[] }>];
