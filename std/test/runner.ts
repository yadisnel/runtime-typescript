// Runs the tests of one file in this process. `rt test` writes the program that calls it: the files
// one after another, each behind a call of `file`, and `main` at the end.
// @internal

import { i64 } from "rt:num";

import { args, exit } from "../cli/process.ts";
import { type Bench, benchesOf, measured, openBenches } from "./bench.ts";
import { closeOpened, restoreMocks, tellFailure } from "./mocks.ts";
import { testCovered, testSeed, testTime, testTimers, testWait } from "./native.ts";
import { allow, enter, record } from "./report.ts";
import {
  closeFiles,
  type Hook,
  openFile,
  type Suite,
  type Test,
  TestContext,
  type TestHook,
} from "./suite.ts";

const NANOS_PER_MILLI = 1e6;
/** The milliseconds that a test has to tell why it failed, and then to close what it opened. */
const CLOSING = 5000;
const LEFT_TIMER = "the test left a timer that has not ended";
/** The steps of the generator that orders the tests: those of Numerical Recipes, in 32 bits. */
const FACTOR = 1_664_525;
const STEP = 1_013_904_223;
const WORD = 2 ** 32;

/** What `rt test` asks of the process, in its arguments: the file, the seed, the pattern and the tags. */
interface Asked {
  readonly path: string;
  readonly seed: number;
  readonly filter: RegExp | null;
  readonly tags: readonly string[];
}

/** A suite that has tests to run, with those of the hooks around them. */
interface Around {
  readonly names: readonly string[];
  readonly before: readonly TestHook[];
  readonly after: readonly TestHook[];
}

/** What is registered from now on is of the file `path`, whose code runs next. */
export function file(path: string): void {
  const { seed } = asked();
  if (seed > 0) {
    testSeed(i64(seed));
  }
  openFile(path);
  openBenches(path);
}

function asked(): Asked {
  const [path = "", seed = "0", filter = "", tags = ""] = args();
  return {
    path,
    seed: Number(seed),
    filter: filter === "" ? null : new RegExp(filter),
    tags: tags === "" ? [] : tags.split(","),
  };
}

function nameOf(names: readonly string[], name: string): string {
  return [...names, name].join(" > ");
}

function isAsked(test: Test, names: readonly string[], wants: Asked): boolean {
  return (wants.filter === null || nameOf(names, test.name).search(wants.filter) >= 0) &&
    (wants.tags.length === 0 || test.tags.some((tag) => wants.tags.includes(tag)));
}

function hasAsked(suite: Suite, names: readonly string[], wants: Asked): boolean {
  return suite.tests.some((test) => isAsked(test, names, wants)) ||
    suite.suites.some((inner) => hasAsked(inner, [...names, inner.name], wants));
}

/** The items in the order of a seed; 0 keeps the order of the file. */
function ordered<T>(items: readonly T[], seed: number): T[] {
  const left = [...items];
  if (seed === 0) {
    return left;
  }
  const out: T[] = [];
  let state = seed % WORD;
  while (left.length > 0) {
    state = (Math.imul(state, FACTOR) + STEP) >>> 0;
    out.push(...left.splice(Math.floor((state / WORD) * left.length), 1));
  }
  return out;
}

/** What is wrong with a test, and where. */
interface Problem {
  readonly text: string;
  readonly stack: string;
}

function problemOf(error: unknown): Problem {
  if (!(error instanceof Error)) {
    return { text: `a value that is no error was thrown: ${String(error)}`, stack: "" };
  }
  const code = error.code === undefined ? "" : ` [${error.code}]`;
  // The stack begins with the name and the message of the error, which are in the text.
  const stack = (error.stack ?? "").replace(`${error.name}: ${error.message}\n`, "");
  return { text: `${error.name}${code}: ${error.message}`, stack };
}

/** Runs `body` and gives what it throws, or that it takes too long. */
async function problemsOf(body: () => Promise<void>, timeout: number): Promise<Problem | null> {
  allow(timeout);
  const run = async (): Promise<Problem | null> => {
    try {
      await body();
      return null;
    } catch (error) {
      return problemOf(error);
    }
  };
  const late = async (): Promise<Problem | null> => {
    await testWait(i64(Math.ceil(timeout)));
    return { text: `the test did not end in ${timeout} ms`, stack: "" };
  };
  return await Promise.race([run(), late()]);
}

/** Runs a test once with its hooks, and gives what is wrong with it. */
async function attempt(test: Test, around: Around, seed: number): Promise<Problem[]> {
  const name = nameOf(around.names, test.name);
  const context = new TestContext(name, test.tags);
  testSeed(i64(seed));
  enter(name);
  // What the hooks of the suite left is theirs.
  testTimers();
  const problems: Problem[] = [];
  // After a hook of `beforeEach` that throws nothing else of the test runs. Those of `afterEach` close something of
  // their own each, so all of them run.
  const run = async (hooks: readonly TestHook[], isChain: boolean): Promise<void> => {
    for (const hook of hooks) {
      const problem = await problemsOf(async () => await hook(context), test.timeout);
      if (problem !== null) {
        problems.push(problem);
        if (isChain) {
          break;
        }
      }
    }
  };
  await run([...around.before, test.body], true);
  await run(around.after, false);
  const untold = problems.length > 0 ? await problemsOf(tellFailure, CLOSING) : null;
  const unclosed = await problemsOf(closeOpened, CLOSING);
  problems.push(...[untold, unclosed].filter((problem) => problem !== null));
  problems.push(...restoreMocks().map((text) => ({ text, stack: "" })));
  problems.push(...testTimers().map((stack) => ({ text: LEFT_TIMER, stack: stack.trimStart() })));
  enter(null);
  return problems;
}

async function runTest(test: Test, around: Around, seed: number): Promise<boolean> {
  const name = JSON.stringify(nameOf(around.names, test.name));
  let problems: Problem[] = [];
  // Each hook may take as long as the test, and what it opened closes after them.
  const longest = test.timeout * (around.before.length + around.after.length + 1) + 2 * CLOSING;
  for (let turn = 0; turn <= test.retries; turn += 1) {
    record("start", [["name", name], ["timeout", JSON.stringify(longest)]]);
    const start = testTime();
    problems = await attempt(test, around, seed);
    const took = (testTime() - start) / NANOS_PER_MILLI;
    record("end", [
      ["name", name],
      ["again", String(problems.length > 0 && turn < test.retries)],
      ["ms", JSON.stringify(took)],
      ["problems", JSON.stringify(problems)],
    ]);
    if (problems.length === 0) {
      return true;
    }
  }
  return false;
}

/**
 * Runs the hooks of a whole suite; it says what they throw and whether none did. After one of `beforeAll` that throws the
 * others do not run.
 */
async function runHooks(
  hooks: readonly Hook[],
  names: readonly string[],
  what: "beforeAll" | "afterAll",
): Promise<boolean> {
  let passed = true;
  for (const hook of hooks) {
    try {
      await hook();
    } catch (error) {
      const name = JSON.stringify(nameOf(names, what));
      record("hook", [["name", name], ["problems", JSON.stringify([problemOf(error)])]]);
      passed = false;
      if (what === "beforeAll") {
        break;
      }
    }
  }
  return passed;
}

/** Runs what a suite has to run, and says whether everything passed. */
async function runSuite(suite: Suite, outer: Around, wants: Asked): Promise<boolean> {
  if (!hasAsked(suite, outer.names, wants)) {
    return true;
  }
  const around: Around = {
    names: outer.names,
    before: [...outer.before, ...suite.beforeEach],
    after: [...suite.afterEach, ...outer.after],
  };
  let passed = await runHooks(suite.beforeAll, outer.names, "beforeAll");
  if (passed) {
    for (const test of ordered(suite.tests, wants.seed)) {
      if (isAsked(test, outer.names, wants)) {
        passed = await runTest(test, around, wants.seed) && passed;
      }
    }
    for (const inner of ordered(suite.suites, wants.seed)) {
      passed =
        await runSuite(inner, { ...around, names: [...outer.names, inner.name] }, wants) && passed;
    }
  }
  return await runHooks(suite.afterAll, outer.names, "afterAll") && passed;
}

/** Runs the benchmarks of the file that the arguments name, one after another in the order of the file. */
export async function mainBench(): Promise<void> {
  const wants = asked();
  closeFiles(wants.path);
  let passed = true;
  for (const one of benchesOf(wants.path)) {
    if (wants.filter === null || one.name.search(wants.filter) >= 0) {
      passed = await runBench(one) && passed;
    }
  }
  record("done", [["cover", JSON.stringify(testCovered())]]);
  exit(passed ? 0 : 1);
}

async function runBench(one: Bench): Promise<boolean> {
  const name = JSON.stringify(one.name);
  try {
    for (const { batch, nanos } of await measured(one)) {
      record("bench", [["name", name], ["batch", String(batch)], ["nanos", JSON.stringify(nanos)]]);
    }
    return true;
  } catch (error) {
    record("bench", [["name", name], ["problems", JSON.stringify([problemOf(error)])]]);
    return false;
  }
}

/** Runs the file that the arguments name, and ends the process with 1 when a test fails. */
export async function main(): Promise<void> {
  const wants = asked();
  const suite = closeFiles(wants.path);
  if (suite === undefined) {
    throw new Error(`this program has no tests of ${JSON.stringify(wants.path)}`);
  }
  const passed = await runSuite(suite, { names: [], before: [], after: [] }, wants);
  record("done", [["cover", JSON.stringify(testCovered())]]);
  exit(passed ? 0 : 1);
}
