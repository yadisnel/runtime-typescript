export class F { m() { return () => this.m()(); } }
export const k = () => () => k()();
export function p() { return { a: () => p().a() }; }
export function q() { return { a: () => missing(), b: () => q() }; }
export function named() { const g = () => named()(); return g; }
export function value() { return function () { return value()(); }; }
export class V { val = () => this.val(); }
