// Calls and messages between the cores of a program (030 FR-002, FR-005). Every core runs this module, and the core 0
// writes what it learns from the others.
import { channel, coreCount, coreId, cores, mapCores, submitTo } from "rt:core";

const CALLS = 200;

let calls = 0;
const heard: string[] = [];
const news = channel<{ from: i32; text: string }>("news");
news.subscribe((message) => {
  heard.push(`${message.from}:${message.text}`);
});

class Refused extends Error {
  override name = "Refused";
  constructor(readonly core: i32) {
    super(`the core ${core} refuses`);
  }
}

/** Calls the core `core` many times at once, and adds what it answers. */
async function sum(core: i32): Promise<number> {
  const numbers = Array.from({ length: CALLS }, (_, at) => at);
  const answers = await Promise.all(numbers.map((number) => submitTo(core, () => {
          calls += 1;
          return { core: coreId(), double: number * 2 };
        })));
  if (answers.some((answer) => answer.core !== core)) {
    throw new Error("another core answered");
  }
  return answers.reduce((total, answer) => total + answer.double, 0);
}

async function ask(): Promise<void> {
  console.log(`cores ${cores().join(" ")} of ${coreCount()}`);
  console.log(`where ${(await mapCores(() => coreId())).join(" ")}`);
  const sums = await Promise.all(cores().map((core) => sum(core)));
  console.log(`sums ${sums.join(" ")}`);
  console.log(`calls ${(await mapCores(() => calls)).join(" ")}`);
  await news.publish({ from: coreId(), text: "first" });
  await submitTo(coreCount() - 1, () => news.publish({ from: coreId(), text: "second" }));
  for (const all of await mapCores(() => heard)) {
    console.log(`heard ${all.join(" ")}`);
  }
  try {
    await submitTo(1, (): number => {
      throw new Refused(coreId());
    });
  } catch (error) {
    console.log(error instanceof Refused ? `${error.message} (${error.core})` : "another error");
  }
}

if (coreId() === 0) {
  await ask();
}
