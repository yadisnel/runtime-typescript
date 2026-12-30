// A task that nothing waits for.

/** Leaves `_task` to itself: when it fails, nothing handles its promise, and the core reports the error. */
export function unattended(_task: Promise<void>): void {}
