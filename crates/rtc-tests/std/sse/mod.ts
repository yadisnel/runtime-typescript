// The exports of `rt:sse` as its contracts declare them, for the programs of the suites that have no `std`.

import type { Ctx } from "rt:http";
import type { Duration } from "rt:time";

export declare function sse<T>(ctx: Ctx, source: AsyncIterable<SseEvent<T> | T>, options?: { retry?: Duration; heartbeat?: Duration; serialize?: (v: T) => string }): Response;

export interface SseEvent<T> { data: T; event?: string; id?: string; retry?: Duration }

export declare function sseClient<T>(url: string | URL, options?: { headers?: HeadersInit; signal?: AbortSignal; lastEventId?: string }): AsyncIterable<SseEvent<T>>;

export declare class EventSource {
  constructor(url: string | URL, init?: { withCredentials?: boolean; headers?: HeadersInit });
}
