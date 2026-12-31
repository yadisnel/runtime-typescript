// A member keeps the kind that it has in the base class.
class A { a = 1; b(): number { return 1; } get c(): number { return 1; } set c(v: number) {} d = (): number => 1; }
class B extends A { override a(): number { return 1; } }
class C extends A { override get a(): number { return 1; } }
class D extends A { override b = (): number => 1; }
class E extends A { override get b(): () => number { return () => 1; } }
class F extends A { override c = 1; }
class G extends A { override c(): number { return 1; } }
class H extends A { override d(): number { return 1; } }
abstract class I { abstract x: number; abstract y(): number; }
class J extends I { get x(): number { return 1; } y = (): number => 1; }
class K extends I { x = 1; get y(): () => number { return () => 1; } }
export {};
