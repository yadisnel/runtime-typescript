# Contract: the back-end trait

### `Backend::compile_module`

```rust
fn compile_module(&self, module: &IrModule, options: &CodegenOptions) -> Result<ObjectFile, CodegenError>;
```

Compiles one module to an ELF relocatable object.

### `Backend::compile_program`

```rust
fn compile_program(&self, program: &IrProgram, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError>;
```

Compiles every module; LLVM may return one object for the whole program (LTO).

### `Backend::name`

```rust
fn name(&self) -> &'static str;
```

`"cranelift"` or `"llvm"`, recorded in the cache key.
