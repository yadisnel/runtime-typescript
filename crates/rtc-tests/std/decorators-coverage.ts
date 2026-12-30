// The coverage of a class with decorators counts what the program wrote, at its place and with its names.
// @covers
function kept(_value: unknown, _context: DecoratorContext): void {}
function twice(
  method: (this: Shop, count: number) => number,
  _context: ClassMethodDecoratorContext<Shop, (this: Shop, count: number) => number>,
): (this: Shop, count: number) => number {
  return function (this: Shop, count: number): number {
    return method.call(this, count) * 2;
  };
}
@kept
class Shop {
  @kept stock: number = 5;
  @kept left(): number {
    return this.stock;
  }
  @twice sell(count: number): number {
    if (count > this.stock) return 0;
    this.stock -= count;
    return count;
  }
  @kept get empty(): boolean {
    return this.stock === 0 || this.stock < 0;
  }
  @kept #hidden(): number {
    return 1;
  }
  lost(): number {
    return this.#hidden();
  }
}
export function run(): string {
  const shop = new Shop();
  return [shop.sell(2), shop.sell(9), shop.left(), shop.empty].join();
}
