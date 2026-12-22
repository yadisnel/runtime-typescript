// A declared class asks for no bodies, values nor `override`, and takes no values.
declare function f(): number;
declare enum E { A = 1, B }
export declare class Shape { readonly x: number; #y: number; constructor(n: number); constructor(s: string); m(a: number): void; get g(): number; set g(v: number); static s(): void; }
export declare class Round extends Shape { x: number; m(a: number): void; get g(): number; override n(): void; }
export class Real extends Shape { declare x: number; m(a: number): void {} }
export declare class Values { x = 1; w: string = "b"; static s = 4; #e = 1; accessor a = 1; readonly n: number = 3; }
export declare class Fixed { readonly a = 1; readonly b = -1; readonly c = `x`; readonly d = true; readonly e = 1n; readonly g = E.A; readonly h = E["B"]; static readonly i = "s"; }
export declare class Computed { readonly a = f(); readonly b = { a: 1 }; readonly c = null; readonly d = "a" + "b"; readonly e = Fixed.i; readonly g = `x${1}`; readonly h = +1; readonly i = -f(); }
export class Own { declare y: number; declare z = 1; }
export abstract class Part { abstract a: number; abstract b: number = 1; abstract get c(): number; }
