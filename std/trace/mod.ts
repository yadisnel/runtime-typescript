// `rt:trace` (053 `contracts/api-observability.md`).

import { current, extract, inject, span } from "./span.ts";

export const trace = { span, current, inject, extract };

export type { SpanContext } from "./context.ts";
export { Span } from "./span.ts";
export { configureTelemetry } from "./telemetry.ts";
