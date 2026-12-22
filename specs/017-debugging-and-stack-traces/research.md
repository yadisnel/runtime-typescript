# Research: 017 Debugging and stack traces

## R1. Own line table

- Decision: D-024.
- Reason: parsing DWARF at run time to print a stack is slow and DWARF is often stripped in production.

## R2. The language and the places of the variables

- Decision: each unit says that its language is C11, and a variable is where the last value that the code gave it is,
  until the registers or the frame lose it.
- Reason: DWARF has no number for TypeScript, and with a number that a debugger does not know it prints no expression.
  With C, `user.name` works through a pointer and no name is taken apart, which C++ does with the `::` of ours. To keep
  every variable alive until the end of its block changes the generated code, and then the code under the debugger is
  not the one that runs.
- Alternatives: DW_LANG_Rust, for which `gdb` prints tagged unions, but it reads the names of the types as Rust paths.
