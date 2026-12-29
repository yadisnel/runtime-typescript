// What `rt:time` asks of the compiler and of the runtime (028). No program imports this file. A zone is its place among
// the names of the database, and an instant is in seconds since the epoch unless its name says another unit.

/** `value` without its fraction as a `T`; `null` when `T` does not hold it, and for a `NaN`. */
export declare function fitting<S, T>(value: S): T | null;
/** The value of the float type `T` nearest to a number. */
export declare function nearest<S, T>(value: S): T;
/** The low bits of an integer as another integer. */
export declare function wrapped<S, T>(value: S): T;
export declare function mulOrNull<T>(a: T, b: T): T | null;
export declare function addOrNull<T>(a: T, b: T): T | null;
export declare function subOrNull<T>(a: T, b: T): T | null;
/** The division rounded towards zero, and what it leaves, with the sign of `a`. */
export declare function quotientOf<T>(a: T, b: T): T;
export declare function remainderOf<T>(a: T, b: T): T;
export declare function numberOf(value: i64): number;
export declare function wholeOf(value: number): i64;

/** The nanoseconds since the epoch. */
export declare function timeNow(): i64;
/** The nanoseconds of a clock that never goes back. */
export declare function timeMonotonic(): i64;
/** The nanoseconds of the text of a duration; the least `i64` for another text and the next one when they do not fit. */
export declare function timeDuration(text: string): i64;
/** The name of a month, from 0, or of a day of the week, from 12 for Monday, in a locale. */
export declare function timeName(tag: string, place: i32): string;
/** `tag`, when it is the tag of a locale. */
export declare function localeChecked(tag: string): string;

/** The zone with this name, or -1. */
export declare function zoneFind(name: string): i32;
/** The zone of the process. */
export declare function zoneSystem(): i32;
export declare function zoneCount(): i32;
export declare function zoneName(zone: i32): string;
/** The seconds east of UTC. */
export declare function zoneOffset(zone: i32, second: i64): i32;
/** The instant at which the clocks of a zone show `local`, as `compatible` of Temporal. */
export declare function zoneInstant(zone: i32, local: i64): i64;
/** The first change of the clocks after an instant, or the greatest `i64`. */
export declare function zoneNext(zone: i32, second: i64): i64;
