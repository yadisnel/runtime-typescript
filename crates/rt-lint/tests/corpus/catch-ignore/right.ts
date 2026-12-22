export async function a(run: () => Promise<number>): Promise<number> {
  try {
    await run();
  } catch (error) {
    console.log(error);
  }
  const own = { catch: (f: () => void): void => f() };
  own.catch(() => {});
  return run().catch(() => 0);
}
