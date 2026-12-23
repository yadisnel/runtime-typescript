// A private name is the one of the class it is written in.
class Parent {
  #foo = 3; static #bar = 5;
  read(): void { const n: number = new Child().#foo; n.toFixed(); Child.#bar; Parent.#bar; }
}
class Child extends Parent { #foo = "foo"; #bar = "bar"; own(): string { return this.#foo + this.#bar; } }
export { Parent, Child };
