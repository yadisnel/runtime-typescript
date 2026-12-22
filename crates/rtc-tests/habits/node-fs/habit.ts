import { readFileSync } from "fs";
import * as files from "node:fs/promises";

export const text: string = readFileSync("notes.txt", "utf8");
export const later: Promise<string> = files.readFile("notes.txt", "utf8");
