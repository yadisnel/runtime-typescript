// The refinements of a type. For TypeScript each one is an optional property that no value has, so a plain value fits the
// refined type; the compiler reads them to make the validator (`rtc-analysis/src/validated.rs`).

/** A number not under `N`. */
export type Min<N extends number> = { readonly __min?: N };

/** A number not over `N`. */
export type Max<N extends number> = { readonly __max?: N };

/** At least `N` graphemes in a string or `N` elements in an array. */
export type MinLength<N extends number> = { readonly __minLength?: N };

/** At most `N` graphemes in a string or `N` elements in an array. */
export type MaxLength<N extends number> = { readonly __maxLength?: N };

/** A string with a match of the regular expression `R`, which has the flag `u`. */
export type Pattern<R extends string> = { readonly __pattern?: R };

/** An address that `<input type=email>` accepts. */
export type Email = string & { readonly __format?: "email" };

/** An absolute URL with the scheme `http` or `https`. */
export type Url = string & { readonly __format?: "url" };

/** A UUID with its hyphens, of any version. */
export type Uuid = string & { readonly __format?: "uuid" };

/** A date with its time and its offset (RFC 3339). */
export type Iso8601 = string & { readonly __format?: "date-time" };

/** A string that loses the white space at its ends before the other refinements see it. */
export type Trim = { readonly __trim?: true };

/** A `number` without decimals. */
export type Integer = { readonly __integer?: true };

/** A value that the check of the refinement `Name` accepts, which `custom` declares. */
export type Custom<Name extends string> = { readonly __custom?: Name };
