+++
severity = "error"
summary = "This machine cannot confine the code that `comptime` runs."
help = "Build on Linux 5.13 or later, with Landlock and seccomp on."
+++

The functions given to `comptime` run while your program is built. Some may come from packages of others. The kernel keeps
them away from your files and from the network, with Landlock and seccomp. Without them the build stops, and there is no
option to run the functions unconfined.

The note says what is missing. In a container, its seccomp profile has to allow the calls of Landlock. `rt check` finds the
errors of the program on any machine.

```ts
export const table: readonly number[] = [1, 2, 3];
```
