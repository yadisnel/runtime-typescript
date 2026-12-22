import { getpid, pause } from "c:unistd";
function sleep(n: number): number {
  return n;
}
export const sum = getpid() + sleep(1) + (await pause());

// native/libc.d.ts
declare module "c:unistd" {
  export function sleep(seconds: number): number;
  export function getpid(): number;
  /** Waits. @blocking */
  export function pause(): Promise<number>;
}
