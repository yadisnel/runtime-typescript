# Contract: `performance`

High-resolution time.

### `performance.now`

```ts
now(): DOMHighResTimeStamp;
```

Monotonic milliseconds with microsecond resolution since `performance.timeOrigin`.

### `performance.timeOrigin`

```ts
readonly timeOrigin: DOMHighResTimeStamp;
```

Process start.

### `performance.mark`

```ts
mark(markName: string, markOptions?: PerformanceMarkOptions): PerformanceMark;
```

Per core.

### `performance.measure`

```ts
measure(measureName: string, startOrMeasureOptions?: string | PerformanceMeasureOptions, endMark?: string): PerformanceMeasure;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `performance.getEntriesByName`

```ts
getEntriesByName(name: string, type?: string): PerformanceEntryList;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `performance.clearMarks`

```ts
clearMarks(markName?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `performance.clearMeasures`

```ts
clearMeasures(measureName?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceEntry.prototype.duration`

```ts
readonly duration: DOMHighResTimeStamp;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceEntry.prototype.entryType`

```ts
readonly entryType: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceEntry.prototype.name`

```ts
readonly name: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceEntry.prototype.startTime`

```ts
readonly startTime: DOMHighResTimeStamp;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceEntry.prototype.toJSON`

```ts
toJSON(): any;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceMark.prototype.detail`

```ts
readonly detail: any;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `PerformanceMeasure.prototype.detail`

```ts
readonly detail: any;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
