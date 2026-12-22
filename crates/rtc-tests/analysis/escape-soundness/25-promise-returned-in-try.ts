// The error of a promise that is returned goes to whoever awaits the function, not to the `catch` around it.
const kept: string[] = [];

class Failure extends Error {
  constructor(readonly part: string) {
    super("failure");
  }
}

async function fails(n: number): Promise<number> {
  throw new Failure(`part ${n}`);
}

async function returned(): Promise<number> {
  try {
    return fails(1);
  } catch {
    return 0;
  }
}

export default {
  async fetch(): Promise<void> {
    try {
      await returned();
    } catch (error) {
      if (error instanceof Failure) {
        kept.push(error.part);
      }
    }
  },
};
