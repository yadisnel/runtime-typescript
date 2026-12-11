# Contract: the LLVM back end

The back end, its bindings and the release build options.

### `LlvmBackend`

```ts
impl Backend for LlvmBackend
```

The back end of 012's trait for release builds.

### `Backend::compile_program (llvm)`

```ts
fn compile_program(&self, program: &IrProgram, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError>;
```

Whole-program: one LLVM module for the application, the TypeScript standard library and the runtime's LLVM bitcode, optimized with the `O3` pipeline and full LTO, then split into code-generation units for parallel machine code.

### `rtc-llvm-sys`

```ts
extern "C" { fn LLVMContextCreate() -> LLVMContextRef; /* … the LLVM-C functions rt calls … */ }
```

Hand-written declarations of the LLVM-C API functions rt uses, with no `llvm-sys` crate (D-046, D-052); a test checks each declaration against the headers of the pinned LLVM.

### `rt build --release`

```ts
rt build --release [--lto full|thin] [--cpu <level>] [--pgo <profile>]
```

Release build: `full` LTO by default; `thin` for faster builds of large programs; `--pgo` with a profile from `--pgo-generate` runs.

### `rt build --pgo-generate`

```ts
rt build --release --pgo-generate
```

An instrumented executable that writes `default.profraw` on exit for profile-guided optimization.
