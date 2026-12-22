# modules-200

A project of 200 modules: `src/main.ts`, `src/config.ts`, 23 routes and 175 library modules that import each
other without cycles. 006 measures the build of its module graph (SC-003) and 057 the development cycle on it.

`rt lint` finds nothing in it, so each export has a module that imports it: a module without the item it is asked for asks
a module it imports.
