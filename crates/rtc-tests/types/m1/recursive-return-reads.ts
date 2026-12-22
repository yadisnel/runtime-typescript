// Reads of what a function returns inside a function it returns: the function lacks a type, and so does what it reads.
function through() { return () => through().x; }
function called() { return () => called()().y; }
function named() { const inner = () => named().x; return inner; }
function added() { return () => added() + 1; }
class Chain { link() { return () => this.link().z; } }
export { through, called, named, added, Chain };
export function a() { return () => { missing; return a().x; }; }
export function b() { return () => missing(b()); }
export function c() { return () => [missing, c()]; }
export function d() { return () => missing; }
export function e() { return { m() { return e().m().x; } }; }
export function f() { return () => f().x + missing; }
