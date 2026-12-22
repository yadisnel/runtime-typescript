import { sleep, getpid } from "c:unistd";
import * as libc from "c:unistd";
export function wait(): number {
  sleep(1); // finds lint::blocking-call
  libc.sleep(2); // finds lint::blocking-call
  return getpid();
}

// native/libc.d.ts
declare module "c:unistd" {
  export function sleep(seconds: number): number;
  export function getpid(): number;
  /** Waits. @blocking */
  export function pause(): Promise<number>;
}
