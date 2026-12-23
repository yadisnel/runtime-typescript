// @filename: main.ts
import { ping, make, table, type Ping, type Row } from "./ping";
import total, { pong, type Pong, type List } from "./pong";
import { inner, Middle, type Deep } from "./index";
const deep: Ping = { pong: { ping: { pong: undefined, n: 1 }, s: "a" }, n: 2 };
const wrong: number = deep.pong?.ping.pong?.ping.pong?.s;
const bad: Pong = { ping: { pong: undefined, n: "x" }, s: "a" };
const list: List<Row> = { value: { cells: { value: 1, next: undefined } }, next: undefined };
const cell: string = list.value.cells.value;
const text: string = make("a").n;
const both: string = make(1);
const sum: string = total;
const viaIndex: string = inner.ping().n;
const middle: number = new Middle().next().name;
const four: Deep = 5;
table.first = 1;
// @filename: ping.ts
import total, { pong, type Pong, type List } from "./pong";
import * as whole from "./pong";
export type Ping = { pong: Pong | undefined; n: number };
export interface Row { cells: List<number> }
export function make(name: string): Ping;
export function make(count: number): Pong;
export function make(value: string | number): Ping | Pong {
  return typeof value === "string" ? ping() : pong();
}
export function ping(): Ping { return { pong: pong(), n: total }; }
export function table(): number { return whole.pong().ping.n; }
table.first = "a";
export type One = whole.Two | 1;
const one: One = 4;
const named: whole.Pong = { ping: ping(), s: 1 };
// @filename: pong.ts
import { ping, type Ping, type One, Kind } from "./index";
export type Pong = { ping: Ping; s: string };
export type List<T> = { value: T; next: List<T> | undefined };
export function pong(): Pong { return { ping: ping(), s: 1 }; }
export type Two = Three | 2;
export type Three = 3 | Kind.A;
const three: One = 3;
const five: One = 5;
export default 1 + 1;
// @filename: index.ts
export * from "./ping";
export * as inner from "./ping";
export { default as sum, type Pong as Renamed } from "./pong";
import type { Two } from "./pong";
import { Last } from "./last";
export enum Kind { A = 7, B = "b" }
export class Middle extends Last { override next(): Middle { return this; } }
export type Deep = Two | 4;
const renamed: Deep = Kind.B;
// @filename: last.ts
import { Middle, Kind, type Renamed } from "./index";
export class Last {
  name = "last";
  kind: Kind = Kind.A;
  next(): Last { return new Middle(); }
  renamed(): Renamed | undefined { return undefined; }
}
const s: number = new Middle().next().renamed()?.s;
