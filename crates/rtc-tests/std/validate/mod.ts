// The exports of `rt:validate` as its contracts declare them, for the programs of the suites until `std/validate` exists.

import type { HashMap } from "rt:collections";
import type { JsonValue } from "rt:json";
import type { Result } from "rt:result";

export declare function validate<T>(value: unknown): T;

export declare function tryValidate<T>(value: unknown): Result<T, ValidationError>;

export declare function is<T>(value: unknown): value is T;

export declare function validator<T>(): Validator<T>;

export declare class ValidationError extends Error { code: "ERR_VALIDATION"; issues: ValidationIssue[] }

export type Min<N extends number> = { readonly __min: N };

export type Max<N extends number> = { readonly __max: N };

export type MinLength<N extends number> = { readonly __minLength: N };

export type MaxLength<N extends number> = { readonly __maxLength: N };

export type Pattern<R extends string> = { readonly __pattern: R };

export type Email = string & { readonly __format: "email" };

export type Url = string & { readonly __format: "url" };

export type Uuid = string & { readonly __format: "uuid" };

export type Iso8601 = string & { readonly __format: "date-time" };

export type Trim = { readonly __trim: true };

export type Integer = { readonly __integer: true };

export declare function custom<T>(name: string, check: (v: T) => string | null): Refinement<T>;

export declare function messages(locale: string, table: Partial<Record<IssueCode, string>>): void;

export declare function jsonSchema<T>(): JsonValue;

// What the contracts name and do not declare.

export interface Validator<T> { validate(value: unknown): T; tryValidate(value: unknown): Result<T, ValidationError> }
export interface ValidationIssue { path: string; code: IssueCode; message: string; params: HashMap<string, string> }
export type IssueCode = "type" | "required" | "min" | "max" | "min_length" | "max_length" | "pattern" | "email" | "url" | "uuid" | "custom";
export interface Refinement<T> { readonly name: string; check(v: T): string | null }
