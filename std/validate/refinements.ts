// The refinements of a type. For TypeScript each one is an optional property that no value has, so a plain value fits the
// refined type; the compiler reads them to make the validator (`rtc-analysis/src/validated.rs`).

/**
 * A number not under `N`.
 * @example
 * ```ts
 * console.log(is<number & Min<18>>(17)); // false
 * ```
 */
export type Min<N extends number> = { readonly __min?: N };

/**
 * A number not over `N`.
 * @example
 * ```ts
 * console.log(is<number & Max<10>>(11)); // false
 * ```
 */
export type Max<N extends number> = { readonly __max?: N };

/**
 * At least `N` graphemes in a string or `N` elements in an array.
 * @example
 * ```ts
 * console.log(is<string & MinLength<1>>("")); // false
 * ```
 */
export type MinLength<N extends number> = { readonly __minLength?: N };

/**
 * At most `N` graphemes in a string or `N` elements in an array.
 * @example
 * ```ts
 * console.log(is<string & MaxLength<3>>("four")); // false
 * ```
 */
export type MaxLength<N extends number> = { readonly __maxLength?: N };

/**
 * A string with a match of the regular expression `R`, which has the flag `u`.
 * @example
 * ```ts
 * console.log(is<string & Pattern<"^[A-Z]{3}$">>("EUR")); // true
 * ```
 */
export type Pattern<R extends string> = { readonly __pattern?: { readonly [pattern in R]: true } };

/**
 * An address that `<input type=email>` accepts.
 * @example
 * ```ts
 * console.log(is<Email>("ada@example.com")); // true
 * ```
 */
export type Email = string & { readonly __format?: "email" };

/**
 * An absolute URL with the scheme `http` or `https`.
 * @example
 * ```ts
 * console.log(is<Url>("example.com")); // false
 * ```
 */
export type Url = string & { readonly __format?: "url" };

/**
 * A UUID with its hyphens, of any version.
 * @example
 * ```ts
 * console.log(is<Uuid>("not one")); // false
 * ```
 */
export type Uuid = string & { readonly __format?: "uuid" };

/**
 * A date with its time and its offset (RFC 3339).
 * @example
 * ```ts
 * console.log(is<Iso8601>("2026-12-30T10:00:00Z")); // true
 * ```
 */
export type Iso8601 = string & { readonly __format?: "date-time" };

/**
 * A string that loses the white space at its ends before the other refinements see it.
 * @example
 * ```ts
 * console.log(validate<string & Trim>("  Ada ")); // Ada
 * ```
 */
export type Trim = { readonly __trim?: true };

/**
 * A `number` without decimals.
 * @example
 * ```ts
 * console.log(is<number & Integer>(1.5)); // false
 * ```
 */
export type Integer = { readonly __integer?: true };

/**
 * A value that the check of the refinement `Name` accepts, which `custom` declares.
 * @example
 * ```ts
 * custom<number>("even", (value) => (value % 2 === 0 ? null : "It has to be even."));
 * console.log(is<number & Custom<"even">>(3)); // false
 * ```
 */
export type Custom<Name extends string> = { readonly __custom?: { readonly [name in Name]: true } };
