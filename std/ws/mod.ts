// `rt:ws` (035): the WebSockets that a program starts and those that it accepts.

export type { ClientSocket } from "./client.ts";
export * as ws from "./namespace.ts";
export { ServerSocket, type SocketHandlers, type UpgradeOptions } from "./server.ts";
export { WebSocket } from "./websocket.ts";
