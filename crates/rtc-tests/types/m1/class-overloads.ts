// Constructors and private methods with overloads.
export class Kept {
  constructor(text: string);
  constructor(count: number, size: number);
  constructor(readonly value: string | number, readonly size?: number) {}
  #own(text: string): string;
  #own(count: number): number;
  #own(value: string | number): string | number {
    return value;
  }
  use(): number {
    return this.#own(1) + this.#own("a").length;
  }
  get(): string;
  get(at: number): number;
  get(at?: number): string | number {
    return at ?? "";
  }
}
export const kept = [new Kept("a").get().length, new Kept(1, 2).get(1).toFixed()];
new Kept(1);
new Kept(true);
new Kept("a").get("b");

export class Unfit {
  constructor(text: string);
  constructor(count: number) {
    void count;
  }
  #same(text: string): string;
  #same(count: number): number {
    return count;
  }
  use() {
    this.#same("a");
  }
}

export class Missing {
  #first(text: string): string;
  #second(): void {}
  #third(text: string);
  use() {
    this.#first("");
    this.#second();
    this.#third("");
  }
}

export class Sides {
  #side(text: string): string;
  static #side(text: string): string {
    return text;
  }
}

export class One {
  constructor(text: string);
  constructor(value: unknown) {
    void value;
  }
  only(text: string): string;
  only(value: unknown): unknown {
    return value;
  }
}
new One(1);
new One("a").only(2);
