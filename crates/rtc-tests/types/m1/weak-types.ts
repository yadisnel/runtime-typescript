// A type whose properties are all optional takes a value with at least one of them.
type W = { c?: string };
declare const s: string; declare const f: () => void; declare const u: string | W; declare const l: { length: number };
export const a: W = 1; export const b: W = s; export const c: W = "x"; export const d: W = [1]; export const e: W = f; export const g: W = true;
export const i: { length?: number } = "abc"; export const j: { toFixed?: () => string } = 1; export const k: W = u; export const m: W = l;
export const n: W | number = 1; export const o: W | number = "x"; export const p: W = null; export const q: { x: W } = { x: 1 };
export function z<T extends string>(t: T): W { return t; } declare function y(w: W): void; y(1); y(f); y(s); y(() => 1);
export class C { d = 1; } export const r: W = new C(); export const t: W = C; export const v: W = Symbol(); export const w: W = 1n;
type Id = string & { mark?: "id" }; export const marked: Id = "a"; export const wrong: Id = 1; export const both: { a?: 1 } & { b?: 2 } = "a";
export function id(text: string): Id { return text; } export const literal: { a?: 1 } & { b?: 2 } = { b: 2 };
export const aa: { search?: string } = "a"; export const ab: { search?: string; length?: number } = s; export const ac: { length?: string } = [1];
export const ad: { toFixed?: string } = 1; export const ae: { search?: (text: string) => number; own?: 1 } = "a";
