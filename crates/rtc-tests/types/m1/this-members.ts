// The members read through `this` have the types they have in the class that extends it.
class P {
  #next?: this;
  static made = 0;
  kids: this[] = [];
  async wait(): Promise<this> { return this; }
  async again(): Promise<this> { const me = await this.wait(); return me; }
  chain() { return this; }
  maybe(on: boolean) { return on ? this : undefined; }
  add(kid: this): this { this.kids.push(kid); this.#next = kid; return this.#next; }
  is(other: P): boolean { return this === other && other === this; }
  bad(): this { return new P(); }
  wrong(): string { return this; }
  missing(): number { return this.made; }
  arrow = (): this => this;
  copy(): P { return { ...this }; }
  key(k: keyof this): void { void this[k]; }
}
class Q extends P { extra = 1; }
const q = new Q();
const n: number = q.chain().add(new Q()).extra;
const s: string = q.maybe(true)?.extra;
q.add(new P());
export { n, s };
