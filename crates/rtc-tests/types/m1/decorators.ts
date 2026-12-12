function wrong(target: string, context: ClassDecoratorContext) {}
@wrong
class A {}
function badMethod(target: number, context: ClassMethodDecoratorContext) {}
class B {
  @badMethod
  run(): void {}
}
function badField(target: undefined, context: ClassFieldDecoratorContext) { return (v: string) => 1; }
class C {
  @badField
  x = "a";
}
function logged<T extends (...args: never[]) => unknown>(target: T, _c: ClassMethodDecoratorContext): T { return target; }
class D {
  @logged
  go(): number { return 1; }
}
@missing
class E {}
export { A, B, C, D, E };
