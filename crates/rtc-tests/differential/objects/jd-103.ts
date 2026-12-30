// divergence: JD-103
// A value of type `any` of the library is checked where a type is asked for.

class Made {
  constructor(readonly width: number) {}
}

class Refused extends Error {
  constructor(readonly width: number) {
    super("refused");
  }
}

class Unmade {
  readonly width: number = 1;
}

interface Named {
  name: string;
}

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

function shown(value: { width: number }): string {
  return typeof value.width;
}

function widthOf(box: Made): string {
  return typeof box.width;
}

const shapes: (() => Promise<string>)[] = [
  () => rejected().catch((error) => {
    const named: Named = error;
    return named.name;
  }),
  () => rejected().catch((error) => {
    const made: Made = error;
    return typeof made.width;
  }),
  () => rejected().catch((error) => {
    const unmade: Unmade = error;
    return typeof unmade.width;
  }),
  () => rejected().catch((error) => {
    const optional: Made | undefined = error;
    return typeof optional?.width;
  }),
  () => rejected().catch((error) => {
    const date: Date = error;
    return typeof date.getTime();
  }),
  () => rejected().catch((error) => shown(error)),
  () => rejected().catch((made: Made) => typeof made.width),
  () => rejected().catch(widthOf),
  () => rejected().catch((error) => {
    const holder: { made: Made } = { made: error };
    return typeof holder.made.width;
  }),
  () => rejected().catch((error) => {
    const { width }: Made = error;
    return typeof width;
  }),
  () => Promise.reject(new Refused(2)).catch((refused: Refused) => `${refused.width}`),
  () => Promise.reject(new Refused(3)).catch((error) => {
    const { width }: Refused = error;
    return `${width}`;
  }),
];

export async function run(): Promise<string> {
  const kinds = [await told(fits), await told(variable), await told(parameter), await told(member)];
  const sizes = [new Made(1).width, new Date(1).getTime()];
  const objects: string[] = [];
  for (const shape of shapes) {
    objects.push(await told(shape));
  }
  return [kinds.join(), sizes.join(), objects.join()].join(";");
}

console.log(await run());
