// @filename: main.ts
import { Store } from "./store.ts";
export function run(): string {
  const store = new Store(3);
  return `${store.slice(1).size} ${store.first().at()} ${Store.isPart(store.first())}`;
}
// @filename: store.ts
import { Part } from "./part.ts";
export class Store {
  #size: number;
  constructor(size: number) { this.#size = size; }
  get size(): number { return this.#size; }
  static isPart(value: unknown): boolean { return value instanceof Part; }
  slice(start: number): Store { return new Store(this.#size - start); }
  first(): Part { return new Part(this, 0); }
}
// @filename: part.ts
import { Store } from "./store.ts";
export class Part {
  readonly #store: Store;
  readonly #place: number;
  constructor(store: Store, place: number) {
    this.#store = store.slice(0);
    this.#place = place;
  }
  get store(): Store { return this.#store; }
  at(): number { return this.store.size + this.#place; }
}
