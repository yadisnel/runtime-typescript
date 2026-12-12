// @noImplicitAny: true
// @noImplicitThis: true
// @target: es5
interface Foo {
    n: number;
    x: number;
}

const explicit = {
    n: 12,
    get x(this:ÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿet x(this: Foo, n:t x() { return this.n } // inside a class, so already correct
}
