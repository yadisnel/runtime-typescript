export async function a(run: () => Promise<void>): Promise<void> {
  try {
    await run();
  } catch {} // finds lint::catch-ignore
  try {
    await run();
  } catch { // finds lint::catch-ignore
    // It may fail.
  }
  await run().catch(() => {}); // finds lint::catch-ignore
}
