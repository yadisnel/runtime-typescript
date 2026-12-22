interface I { x: { a: "a" }; }
let c: I = class { static x = { a: "a" }; };
let d: I = class { static x = { a: "b" }; };
let { c: c4 = class { static x = { a: "a" } } }: { c?: I } = {};
export {};
