# Data model: 012 Cranelift code generation

`CodegenOptions` has the target, the level of its instructions (`build.cpu`), the build mode (development, release or test)
and the number of threads. Frame pointers are always on, and the IR says which arithmetic is checked.

`ObjectFile` has the name of its module, the ELF bytes and two fragments that need the whole program:

- the `.rt_lines` fragment: the files, and for each function its symbol, its size and the place of the source of each
  range of its code. 017 joins the fragments once the link gives each function its address;
- the type table fragment: for each shape its key, the key of its superclass, its size, the offsets of its pointers and
  the functions of its vtable; for each type of array and of promise its key, its size and the offsets of its pointers;
  for each module binding, the offsets of its pointers.
