# Contract: the back-end trait

### `Backend::compile_module`

```rust
fn compile_module(&self, module: &IrModule, options: &CodegenOptions) -> Result<ObjectFile, CodegenError>;
```

Compiles one module to an ELF relocatable object. The result depends only on the module and the options. `ObjectFile` has
the name of the module, the bytes of the object, the fragment of `.rt_lines` and the fragment of the type table. An `async`
function that still has its `suspend` points is a `CodegenError`: the state machines of the lowering replace them before the
back end.

### `Backend::compile_program`

```rust
fn compile_program(&self, program: &IrProgram, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError>;
```

Compiles every module in parallel, on `options.workers` threads, and adds the program object of
`contracts/program-object.md` and the object `@lines` with the table of lines (`contracts/rt-lines.md`) at the end. LLVM may return one object for the whole program (LTO).

### `Backend::compile_program_object`

```rust
fn compile_program_object(&self, types: &[&TypeFragment], program: &Program, options: &CodegenOptions) -> Result<ObjectFile, CodegenError>;
```

Compiles the program object alone. The driver calls it with the fragments of objects that come from the cache, so
that only the modules that changed are compiled.

### `Backend::name`

```rust
fn name(&self) -> &'static str;
```

`"cranelift"` or `"llvm"`, recorded in the cache key.

### `Backend::processor`

```rust
fn processor(&self, options: &CodegenOptions) -> String;
```

The features of the machine that compiles when `build.cpu` is `native`, and nothing for any other level. The cache key has it,
so a cache that goes to a machine with another processor gives it no code that it cannot run.

### `Backend::whole`

```rust
fn whole(&self) -> Option<Vec<u8>>;
```

What the output depends on besides the program and the options when the back end compiles the program as one; the cache key has
it. `None` when each module has its object.
