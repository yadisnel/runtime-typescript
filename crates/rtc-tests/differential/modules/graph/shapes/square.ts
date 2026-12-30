import { loaded } from "../log.ts";

loaded("square");

export const square = (side: number): number => side ** 2;
