// A constructor writes the readonly fields of its own class only, and a private method is never written.
class Base { constructor(readonly x: number) { this.x = 0; } readonly y = 1; }
class Same extends Base { constructor(x: number) { super(x); this.x = 1; this.y = 2; } }
class Again extends Base { override readonly x: number; constructor(x: number) { super(x); this.x = 1; } }
class Param extends Base { constructor(override readonly x: number) { super(x); this.x = 1; } }
class Runner { #run(): void {} set(): void { this.#run = () => {}; this.#run(); } }
class Tag { get p(): string { return "a"; } q(): number { return 1; } r = 1; }
class Field extends Tag { override p = "b"; override r = 2; }
class Parameter extends Tag { constructor(public override p: string) { super(); } }
export { Same, Again, Param, Runner, Field, Parameter };
