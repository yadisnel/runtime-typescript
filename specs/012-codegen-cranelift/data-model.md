# Data model: 012 Cranelift code generation

Codegen options: back end, target, CPU level, build mode (development, release, test), frame pointers (always on),
checked arithmetic (on in development and test). An object file: ELF bytes, the symbol list, the `.rt_lines` fragment
and the type table fragment.
