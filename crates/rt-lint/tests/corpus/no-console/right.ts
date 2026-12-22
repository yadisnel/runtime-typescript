import { start } from "./start";
start({ log: () => undefined });
console.log("ready");
// src/start.ts
export function start(console: { log: () => void }): void {
  console.log();
}
// scripts/seed.ts
console.log("seeded");
export {};
