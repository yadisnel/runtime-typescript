// The error classes (005 `contracts/api-errors.md`). A program that names one of them has this module, which it imports
// without writing it. The runtime makes errors too (010 `contracts/layouts.md`): their fields are the ones of these
// classes, in this order.

declare function captureStack(error: Error): void;
declare function stackOf(error: Error): string;
declare function errorStackLimit(): number;
declare function errorSetStackLimit(limit: number): void;

export class Error {
  static get stackTraceLimit(): number {
    return errorStackLimit();
  }
  static set stackTraceLimit(limit: number) {
    errorSetStackLimit(limit);
  }
  name: string = "Error";
  message: string;
  cause?: Error;
  code?: string;
  constructor(message?: string, options?: { cause?: Error }) {
    this.message = message ?? "";
    const cause = options?.cause;
    if (cause !== undefined) {
      this.cause = cause;
    }
    captureStack(this);
  }
  get stack(): string {
    return stackOf(this);
  }
  toString(): string {
    if (this.name === "") {
      return this.message;
    }
    return this.message === "" ? this.name : `${this.name}: ${this.message}`;
  }
}
export class TypeError extends Error {
  override name: string = "TypeError";
}
export class RangeError extends Error {
  override name: string = "RangeError";
}
export class SyntaxError extends Error {
  override name: string = "SyntaxError";
}
export class ReferenceError extends Error {
  override name: string = "ReferenceError";
}
export class URIError extends Error {
  override name: string = "URIError";
}
export class EvalError extends Error {
  override name: string = "EvalError";
}
export class AggregateError extends Error {
  override name: string = "AggregateError";
  errors: Error[];
  constructor(errors: Iterable<Error>, message?: string, options?: { cause?: Error }) {
    super(message, options);
    this.errors = [...errors];
  }
}
export class SuppressedError extends Error {
  override name: string = "SuppressedError";
  error: Error;
  suppressed: Error;
  constructor(error: Error, suppressed: Error, message?: string) {
    super(message);
    this.error = error;
    this.suppressed = suppressed;
  }
}
