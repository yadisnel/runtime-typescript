// divergence: JD-103
// A value of type `any` of the library is checked where a type is asked for.

async function told(work: () => Promise<string>): Promise<string> {
  try {
    return await work();
  } catch (error) {
    return error instanceof Error ? error.name : "other";
  }
}

function rejected(): Promise<string> {
  return Promise.reject(new RangeError("no"));
}

async function fits(): Promise<string> {
  return await rejected().catch((error) => {
    const reason: Error = error;
    return reason.message;
  });
}

async function variable(): Promise<string> {
  return await rejected().catch((error) => {
    const reason: number = error;
    return typeof reason;
  });
}

async function parameter(): Promise<string> {
  return await rejected().catch((reason: string) => typeof reason);
}

async function member(): Promise<string> {
  const [settled] = await Promise.allSettled([rejected()]);
  const reason: string = settled?.status === "rejected" ? settled.reason : "";
  return typeof reason;
}

export async function run(): Promise<string> {
  return [await told(fits), await told(variable), await told(parameter), await told(member)].join();
}

console.log(await run());
