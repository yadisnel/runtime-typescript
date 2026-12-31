// The exports of `rt:validate` as its contract declares them, for the programs of the suites that have no `std`.

import type { Result } from "rt:result";

export declare function validate<T>(value: unknown): T;

export declare function tryValidate<T>(value: unknown): Result<T, ValidationError>;

export declare function is<T>(value: unknown): value is T;

export declare function validator<T>(): Validator<T>;

export interface Validator<T> { validate(value: unknown): T; tryValidate(value: unknown): Result<T, ValidationError>; }

export declare class ValidationError extends Error { readonly code: "ERR_VALIDATION"; readonly issues: readonly ValidationIssue[]; }

export interface ValidationIssue { readonly path: string; readonly code: IssueCode; readonly message: string; readonly params: ValidationParams; }

export interface ValidationParams { readonly expected: string; readonly received: string; }

export type IssueCode = "required" | "type" | "enum" | "integer" | "min" | "max" | "minLength" | "maxLength" | "pattern" | "format" | "unknownField" | "depth" | "custom";

export type Min<N extends number> = { readonly __min?: N };

export type Max<N extends number> = { readonly __max?: N };

export type MinLength<N extends number> = { readonly __minLength?: N };

export type MaxLength<N extends number> = { readonly __maxLength?: N };

export type Pattern<R extends string> = { readonly __pattern?: { readonly [pattern in R]: true } };

export type Email = string & { readonly __format?: "email" };

export type Url = string & { readonly __format?: "url" };

export type Uuid = string & { readonly __format?: "uuid" };

export type Iso8601 = string & { readonly __format?: "date-time" };

export type Trim = { readonly __trim?: true };

export type Integer = { readonly __integer?: true };

export type Custom<Name extends string> = { readonly __custom?: { readonly [name in Name]: true } };

export declare function custom<T>(name: string, check: (v: T) => string | null): Refinement<T>;

export interface Refinement<T> { readonly name: string; check(v: T): string | null; }

export declare function messages(locale: string, table: Partial<Record<IssueCode, string>>): void;

export declare function followLocale(active: () => string): void;

export declare function jsonSchema<T>(): unknown;
