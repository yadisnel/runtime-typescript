// A type whose argument grows at each level. Its values end, but its types do not.
interface Nested<T> {
    readonly value: T;
    readonly inner?: Nested<readonly T[]>;
}

const nested = comptime((): Nested<number> => ({ value: 1, inner: { value: [2] } })); // @error: not-serializable `` Nested<number>
console.log(nested.value);
