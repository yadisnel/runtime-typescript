// What it costs to go to another core and back, and to give a message to every core. It prints the nanoseconds of each one in
// each round. It runs on as many cores as `RT_CORES` says.
import { channel, coreCount, coreId, mapCores, submitTo } from "rt:core";

const ROUNDS = 7;
const TRIPS = 100_000;
const MESSAGES = 2_000;
const NANOSECONDS = 1_000_000;
/** The other end of the trips. */
const OTHER = 1;

/** When this core got each message. */
let arrivals: number[] = [];

async function trips(): Promise<number> {
  const begin = performance.now();
  let sum = 0;
  for (let trip = 0; trip < TRIPS; trip += 1) {
    sum += await submitTo(OTHER, () => trip);
  }
  const taken = performance.now() - begin;
  if (sum !== TRIPS * (TRIPS - 1) / 2) {
    throw new Error("A trip gave another value");
  }
  return taken * NANOSECONDS / TRIPS;
}

/** From before a message is published until the last core has it. The clock is one for the whole process. */
async function broadcast(): Promise<number> {
  await mapCores(() => {
    arrivals = [];
  });
  const news = channel<number>("news");
  const sent: number[] = [];
  while (sent.length < MESSAGES) {
    sent.push(performance.now());
    await news.publish(sent.length);
  }
  const ofCores = await mapCores(() => arrivals);
  let sum = 0;
  for (const [message, begin] of sent.entries()) {
    const last = Math.max(...ofCores.map((own) => own[message] ?? Number.POSITIVE_INFINITY));
    sum += last - begin;
  }
  return sum * NANOSECONDS / MESSAGES;
}

/** The modules run on every core, and only the first one measures. */
if (coreId() === 0) {
  await mapCores(() => {
    channel<number>("news").subscribe(() => {
      arrivals.push(performance.now());
    });
  });
  const trip: number[] = [];
  const all: number[] = [];
  while (trip.length < ROUNDS) {
    trip.push(await trips());
    all.push(await broadcast());
  }
  console.log(JSON.stringify({ cores: coreCount(), trip, broadcast: all }));
}
