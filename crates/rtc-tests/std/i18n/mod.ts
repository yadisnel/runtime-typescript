// The exports of `rt:i18n` as its contracts declare them, for the programs of the suites until `std/i18n` exists.

import type { Ctx } from "rt:http";
import type { decimal } from "rt:num";
import type { Duration, PlainDate, Timestamp, ZonedDateTime } from "rt:time";

export declare function defineMessages<M extends MessageTree<M>, L extends string>(base: M, translations: Record<L, DeepPartial<M> | (() => Promise<DeepPartial<M>>)>): Messages<M>;

export declare function useT<M>(messages: Messages<M>): (key: KeyOf<M>, vars?: object) => string;

export declare function locale(ctx?: Ctx): string;

export declare function setLocale(ctx: Ctx, locale: string): void;

export declare function negotiate(acceptLanguage: string, available: readonly string[], fallback: string): string;

export declare function formatNumber(n: number | decimal | i64, options?: Intl.NumberFormatOptions & { locale?: string }): string;

export declare function formatDate(d: Date | Timestamp | ZonedDateTime | PlainDate, options?: Intl.DateTimeFormatOptions & { locale?: string }): string;

export declare function formatRelative(d: Duration | Timestamp, options?: { locale?: string; numeric?: "always" | "auto" }): string;

export declare function formatList(items: readonly string[], options?: { locale?: string; type?: "conjunction" | "disjunction" | "unit" }): string;

export declare function plural(n: number | i64, locale?: string): "zero" | "one" | "two" | "few" | "many" | "other";

export declare function displayName(code: string, type: "region" | "language" | "currency" | "script", locale?: string): string;

export declare function compare(a: string, b: string, locale?: string): i32;

export declare class Messages<M> {
  t<K extends KeyOf<M>>(key: K, vars?: VarsOf<M, K>, locale?: string): string;
  has(key: string, locale: string): boolean;
}

// What the contracts name and do not declare.

export type MessageTree<M> = { readonly [K in keyof M]: M[K] extends object ? MessageTree<M[K]> : string };
export type DeepPartial<M> = { readonly [K in keyof M]?: M[K] extends string ? string : DeepPartial<M[K]> };
export type KeyOf<M> = keyof M & string;
export type VarsOf<M, K extends KeyOf<M>> = object;
