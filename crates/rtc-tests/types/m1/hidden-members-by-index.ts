// TS4105 for a private or a protected member named in an indexed access of a type parameter.

class A { private a = 1; protected p = 1; b = 2; }
class B { private a = "s"; }
export type One<T extends A> = T["a"];
export type Two<T extends A> = T["p"];
export type Three<T extends A> = T["b"];
export type Four<T extends A> = [T["a"], (T | B)["a"]];
export type Five<T extends A | B> = T["a"];
export type Six = A["a"];
export type Seven<T extends A & B> = T["a"];
