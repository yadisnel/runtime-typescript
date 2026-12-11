# Contract: `performance`

High-resolution time.

### `performance.now`

```ts
now(): f64;
```

Monotonic milliseconds with microsecond resolution since `performance.timeOrigin`.

### `performance.timeOrigin`

```ts
readonly timeOrigin: f64;
```

Process start.

### `performance.mark`

```ts
mark(name: string): PerformanceMark;
```

Per core.

### `performance.measure`

```ts
measure(name: string, start?: string, end?: string): PerformanceMeasure;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `performance.getEntriesByName`

```ts
getEntriesByName(name: string): PerformanceEntry[];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `performance.clearMarks`

```ts
clearMarks(name?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `performance.clearMeasures`

```ts
clearMeasures(name?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
