// The server of NATS that the program shares with other processes, the one of `NATS_URL`.
import { get as variable } from "../config/env.ts";
import { connect, type NatsClient } from "./client.ts";

const DEFAULT_URL = "nats://127.0.0.1:4222";

let connected: Promise<NatsClient> | undefined;

/** The client of this core. A server that did not answer is tried again the next time. */
export async function usualServer(): Promise<NatsClient> {
  connected ??= connect((variable("NATS_URL") ?? DEFAULT_URL).split(","));
  try {
    return await connected;
  } catch (error) {
    connected = undefined;
    throw error;
  }
}
