+++
severity = "error"
summary = "A function given to `comptime` reads the clock, and the build has no date."
help = "Set `SOURCE_DATE_EPOCH` to the seconds since 1970 of the date that the build has."
+++

Two builds of the same code give the same executable. The time when each one runs would change it, so a function given to
`comptime` has the clock only when you say what it shows: `SOURCE_DATE_EPOCH=1767225600 rt build`. Many tools read that
variable. For the date of the last commit, use what `git log -1 --format=%ct` prints.

`new Date()` and `Date.now()` give that time in the call, in UTC. When your program runs they give the
time of the machine.

```ts
export const released = comptime(() => Date.UTC(2026, 0, 1));
```
