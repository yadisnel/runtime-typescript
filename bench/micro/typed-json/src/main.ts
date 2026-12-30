// 026 SC-002 and SC-003: `json.parse` and `json.stringify` of `twitter.json`, which `run.sh` leaves in the folder where the
// program runs, and `json.stringify` of the message of TechEmpower. It prints the milliseconds of each round, how many times
// each one does its work, and the bytes that it reads or writes each time.
import { readText } from "rt:fs";
import { json } from "rt:json";

import type { Answer } from "./twitter.ts";

const TIMES = 200;
const MESSAGES = 5_000_000;
const ROUNDS = 7;

interface Message {
  message: string;
}

/** The milliseconds of `times` runs of `work`, which gives `expected` each time. */
function timed(times: number, expected: number, work: () => number): number {
  const begin = Date.now();
  let sum = 0;
  for (let time = 0; time < times; time += 1) {
    sum += work();
  }
  const spent = Date.now() - begin;
  if (sum !== expected * times) {
    throw new Error("A round gave another value");
  }
  return spent;
}

const text = await readText("twitter.json");
const answer = json.parse<Answer>(text);
const written = json.stringify(answer);
const message: Message = { message: "Hello, World!" };
const rounds: { parse: number[]; stringify: number[]; message: number[] } = {
  parse: [],
  stringify: [],
  message: [],
};
for (let round = 0; round < ROUNDS; round += 1) {
  rounds.parse.push(
    timed(TIMES, answer.statuses.length, () => json.parse<Answer>(text).statuses.length),
  );
  rounds.stringify.push(timed(TIMES, written.length, () => json.stringify(answer).length));
  rounds.message.push(
    timed(MESSAGES, json.stringify(message).length, () => json.stringify(message).length),
  );
}
const bytes = {
  read: new TextEncoder().encode(text).length,
  written: new TextEncoder().encode(written).length,
};
console.log(JSON.stringify({ ...rounds, times: TIMES, messages: MESSAGES, ...bytes }));
