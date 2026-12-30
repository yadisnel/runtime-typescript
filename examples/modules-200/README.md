# modules-200

A project of 200 modules: `src/main.ts`, `src/config.ts`, 23 routes and 175 library modules that import each
other without cycles. The benchmarks measure the build of its module graph and the development cycle on it.

Every export is imported by another module, so `rt lint` reports nothing.
