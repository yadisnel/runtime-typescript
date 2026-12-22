// A `throw` rejects the promise, and `await` throws it again where the function waits, with its `catch` and `finally`.
class Failure extends Error {
  constructor(readonly reason: number) {
    super(`failure ${reason}`);
  }
}

const steps: string[] = [];

async function fails(code: number, late: boolean): Promise<number> {
  if (late) {
    await 0;
  }
  if (code > 0) {
    throw new Failure(code);
  }
  return code;
}

async function caught(code: number): Promise<string> {
  try {
    const value = await fails(code, true);
    return `ok ${value}`;
  } catch (error) {
    return error instanceof Failure ? `caught ${error.reason}` : "other";
  } finally {
    steps.push(`finally ${code}`);
    await 0;
    steps.push(`end ${code}`);
  }
}

// The `catch` gets the error of `await`, and not the one of a promise that is returned.
async function returned(waits: boolean): Promise<number> {
  try {
    if (waits) {
      return await fails(7, false);
    }
    return fails(8, false);
  } catch (error) {
    return -1;
  } finally {
    steps.push("left");
  }
}

async function outer(waits: boolean): Promise<string> {
  try {
    return `${await returned(waits)}`;
  } catch (error) {
    return error instanceof Failure ? error.message : "other";
  }
}

export async function run(): Promise<string> {
  steps.push(await caught(0), await caught(3));
  steps.push(await outer(true), await outer(false));
  return steps.join(", ");
}
