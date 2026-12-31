// The same requests as `bench/apps/reqwest`, with the client of rt: asks for UPSTREAM with WORKERS requests at a time
// during SECONDS. Each of the CORES has its part of them, and writes how many answers it had in a second.
import { env } from "rt:config";

const MILLIS_IN_A_SECOND = 1000;

const upstream = env.require("UPSTREAM");
const workers = Math.ceil(Number(env.require("WORKERS")) / Number(env.require("CORES")));
const millis = Number(env.require("SECONDS")) * MILLIS_IN_A_SECOND;

/** The answers of one worker until `end`. */
async function worker(end: number): Promise<number> {
  let answers = 0;
  while (performance.now() < end) {
    const answer = await fetch(upstream);
    if (!answer.ok) {
      throw new Error(`the upstream answers with ${answer.status}`);
    }
    await answer.text();
    answers += 1;
  }
  return answers;
}

const begin = performance.now();
const counts = await Promise.all(Array.from({ length: workers }, () => worker(begin + millis)));
const total = counts.reduce((sum, count) => sum + count, 0);
console.log(`${total / (performance.now() - begin) * MILLIS_IN_A_SECOND}`);
