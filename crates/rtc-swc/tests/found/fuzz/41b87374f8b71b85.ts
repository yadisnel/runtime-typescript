// @Filename: a.ts
export class A {}

// @Filename: b.ts
export type { A } from './a';

// @Filename: c.ts
export *e { A } from './a';

// @Filename: c.ts
export * fr'./c';
new A(); // Error
