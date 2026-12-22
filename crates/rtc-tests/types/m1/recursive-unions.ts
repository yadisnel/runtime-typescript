// An alias that names itself through a tuple is told apart as the union it is.
type E = B | 'true' | 'false'; type B = ['and', ...E[]] | ['not', E];
export function g(e: E): void { if (Array.isArray(e)) { const n: 0 = e; void n; } else { const n: 0 = e; void n; } }
export function h(x: string | string[] | readonly number[]): void { if (Array.isArray(x)) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function i(x: [1, 2] | "a"): void { if (Array.isArray(x)) { const n: 0 = x; void n; } }
