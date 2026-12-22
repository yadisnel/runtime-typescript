import type { Ctx } from "rt:http";
export declare function draftMode(ctx: Ctx): { isEnabled: boolean; enable(): void; disable(): void };
