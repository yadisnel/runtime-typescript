const a: string = new Box<number>(1).first();
const b: string = new Plain().one();
const c: string = new Written<number>(1).first();
const d: string = new Box<number>(1).item;
class Box<T> { constructor(readonly item: T) {} first() { return this.item; } }
class Written<T> { constructor(readonly item: T) {} first(): T { return this.item; } }
class Plain { one() { return 1; } }
export { a, b, c, d };
