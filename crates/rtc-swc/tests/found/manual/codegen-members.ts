class A extends B {
  override x = 1;
  y = (1, 2);
  static z = (3, 4);
  #w = (5, 6);
  override m() {}
}
const o = { m<T>(a: T): T { return a; }, get g(): number { return 1; }, async *n<U>(): AsyncGenerator<U> {} };
