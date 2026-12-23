// @filename: main.ts
import { Both } from "./both";
import { Child } from "./child";
const child = new Child<string>();
child.add("a");
const count: number = child.size;
const both: number = new Both<string>().size;
// @filename: child.ts
import { Table } from "./table";
export class Child<K> extends Table<K> {
  add(key: K): number { return this.numberOf(key); }
}
// @filename: both.ts
import { made } from "./made";
import { Table } from "./table";
export class Both<K> extends Table<K> {
  private readonly own = made();
  sum(): number { return this.own + this.size; }
}
// @filename: table.ts
import { made } from "./made";
import { numberOf } from "./names";
export abstract class Table<K> {
  protected readonly items: K[] = [];
  private secret = made();
  get size(): number { return this.items.length + this.secret; }
  protected numberOf(key: K): number { return numberOf(key, this.secret); }
}
// @filename: made.ts
import type { Named } from "./names";
export declare function made(): number;
export declare function own(value: Named): number;
// @filename: names.ts
import { made } from "./made";
export interface Named { name: string }
export function numberOf<K>(key: K, secret: number): number { return made() + secret + String(key).length; }
