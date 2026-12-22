// A member that overrides one of a generic base is compared with it under the type arguments of `extends`.
abstract class A<T> { t: T; abstract foo(): T; abstract bar(t: T): void; constructor(t: T) { this.t = t; } }
class E<T> extends A<T> { foo(): T { return this.t; } bar(t: T): void {} }
class F<T> extends A<T> { bar(t: T): void {} foo(): T { return this.t; } }
class G<T> extends A<T> { bar(t: number): void {} foo(): T { return this.t; } }
class H extends A<number> { bar(t: string): void {} foo(): number { return this.t; } }
