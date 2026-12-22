import { start } from "./start";
start();
// src/start.ts
export function start(): void {
  console.log("ready"); // finds lint::no-console
  console.error("wrong"); // finds lint::no-console
}
