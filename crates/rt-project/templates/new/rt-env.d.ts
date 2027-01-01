// The global declarations of an rt project. `rt new` writes this file and `rt check` writes it again when the toolchain
// changes. For the official TypeScript compiler the numeric types are aliases of `number`; rt compiles them to native
// integers and floats.

/** Signed 32-bit integer. */
type i32 = number;

/** Signed 64-bit integer; values beyond ±2^53 are exact in rt only. */
type i64 = number;

/** Unsigned 8-bit integer. */
type u8 = number;

/** Unsigned 32-bit integer. */
type u32 = number;

/** Unsigned 64-bit integer. */
type u64 = number;

/** 32-bit float. */
type f32 = number;

/** 64-bit float, the same as `number`, named for symmetry in signatures. */
type f64 = number;

/** The request context, generic in the route parameters; `rt:http` declares its members. */
interface Ctx<P extends object = object> { /* declared by rt:http */ }

/** Evaluates `f` during the build. */
declare function comptime<T>(f: () => T): T;

/** The compile-time constants of the build. */
interface RtEnv { readonly mode: "development" | "release" | "test"; readonly target: "linux-x64" | "linux-arm64"; }
declare const rt: RtEnv;

/** The place of the module in its project: `src/main.ts`, its folder and its `file:` URL. */
interface ImportMeta { url: string; readonly filename: string; readonly dirname: string; }

/**
 * The errors of rt have the `code` of Node.js, a string. It is `any` here because the `code` of the `DOMException` of the
 * DOM is a number.
 */
interface Error { code?: any; }
interface ErrorConstructor { stackTraceLimit: number; }
