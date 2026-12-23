// Functions with an environment that wait for a promise made elsewhere: what they capture lives as long as they do.
function call(work: () => Promise<void>): Promise<void> {
  return work();
}

export async function run(): Promise<string> {
  const { promise, resolve } = Promise.withResolvers<number>();
  const log: string[] = [];
  let total = 0;
  const arrow = async (): Promise<void> => {
    total += await promise;
    log.push(`arrow ${total}`);
  };
  async function named(): Promise<void> {
    total += await promise;
    log.push(`named ${total}`);
    if (total < 30) {
      await named();
    }
  }
  const first = arrow();
  const second = named();
  const third = call(async () => {
    const before = total;
    log.push(`given ${before} ${await promise}`);
  });
  resolve(7);
  await first;
  await second;
  await third;
  return `${log.join()} ${total}`;
}
