// @filename: types.ts
export interface Box<T extends string> {
  value: T;
}
type Key = "a" | "b";
type Inner<T> = { [K in Key]: T };
export type Pair<T> = { [K in Key]: T };
export { type Inner as Renamed };
export class Cell<T> {
  constructor(public item: T) {}
}

// @filename: again.ts
export { type Pair as Couple } from "./types";
export * from "./types";

// @filename: main.ts
import { type Box, type Pair, type Renamed } from "./types";
import { type Couple, type Box as Crate } from "./again";
import * as all from "./types";
let box: Box<"x"> = { value: "y" };
let wrong: Box<number>;
let bare: Box;
let pair: Pair<number> = { a: 1, b: "" };
let renamed: Renamed<number> = { a: 1, b: "" };
let couple: Couple<number> = { a: 1, b: "" };
let crate: Crate<"x"> = { value: "y" };
let member: all.Box<"x"> = { value: "y" };
let mapped: all.Pair<number> = { a: 1, b: "" };
let cell: all.Cell;
let plain: import("./types").Pair<number> = { a: 1, b: "" };
let inType: import("./types").Box<"x"> = { value: "y" };
let whole: import("./types") = 1;
let missing: import("./types").Nope = 1;
let nowhere: import("./nope").Nope = 1;
type Passed<T> = import("./again").Box<T>;
type Fits<T extends string> = import("./again").Box<T>;
