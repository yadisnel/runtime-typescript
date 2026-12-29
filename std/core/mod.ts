// `rt:core` (030): the cores of the process, and how one sends work and messages to the others.

export type { ChannelBackend } from "./backend.ts";
export { BroadcastChannel, channel, Subscription } from "./channel.ts";
export type { Sendable } from "./sendable.ts";
export { coreCount, coreId, type CoreId, cores, local, mapCores, submitTo } from "./smp.ts";
