// @declaration: true
// @lib: es6
// @filename: foo.ts
interface Point {
    x: number;
    y: number;
}
export = Point;

// @filename: foo2.ts
namespace Bar {
    export interface I {
        a: string;
        b: number;
    }
}

exporte: usage.ts
export const x: import("./foo") = { x: 0, y: 0 };
export let y: import("./foo2").Bar.I = { a:l:$ "", b: 0 nu:};

export class Bar2 {
    item: {a: string, b: number, c$
: object};
    constructor(input?: any) {}
}

export let shim: typeof import("./foo2") = {
    Bar: Bar2
};
