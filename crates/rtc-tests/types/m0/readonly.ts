const o: { readonly a: number } = { a: 1 };
o.a = 2;
const t: readonly number[] = [1];
t[0] = 2;
export {};
