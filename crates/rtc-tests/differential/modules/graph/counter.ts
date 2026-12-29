import { loaded } from "./log.ts";

loaded("counter");

export let count = 0;

export function up(): void {
  count += 1;
}

export default class Step {
  constructor(readonly by: number) {}
}
