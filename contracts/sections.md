# Contract: the sections of rt

The sections that rt adds to an executable. All are read-only and stay with `--strip`. The numbers are little-endian.

| Section | Contents | Written by |
| --- | --- | --- |
| `.rt_assets` | Embedded assets, at most 4 GiB | The object of rt |
| `.rt_pages` | Prerendered pages | The object of rt |
| `.rt_routes` | Route table | The object of rt |
| `.rt_fn` | Table of server functions | The object of rt |
| `.rt_locales` | Data of the locales, only in a program that uses `Intl` | The object of rt |
| `.rt_zones` | Time zones that the program can name, only in a program that uses them | The object of rt |
| `.rt_manifest` | Manifest, bill of materials and licenses | The object of rt |
| `.rt_lines` | Line tables | the linker, from the fragments of the modules |
| `.rt_types` | Types of the collector | The program object |

The object of rt is `rt-sections.o`, which `rtc-link` makes in memory. It starts each section at a multiple of 16 and
leaves out the ones without contents.

The program finds a section between the symbols `__start_<name>` and `__stop_<name>`, with the dot of the name:
`__start_.rt_types`. The linker defines them, both with the value 0 when no object has the section. It joins the pieces
of the objects in the order of the link, with zeros between them where a piece asks for an alignment.

## The symbols of the program

`rt-start` takes `rt_program_init`, `rt_program_roots`, `rt_program_handler` and the section `.rt_types` from the
program object (`contracts/program-object.md`). It registers the types before the cores start; on each core it adds
the module bindings to the roots of the heap, and then it initializes the modules. When `rt_program_handler` is not zero,
the core then serves requests with it at the address of `rt_program_settings`, or at the port of the variable
`PORT` when it is set. The rest of `rt_program_settings` changes the plan of the cores, the heaps and the limits of the
server.

## `.rt_locales`

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | `RTLC` |
| 4 | 4 | Version of this layout, 1 |
| 8 | 4 | Length of the tag of the default locale, `i18n.default` |
| 12 | 4 | Length of the bundles of CLDR with the locales of `i18n.locales` |
| 16 | 4 | Length of the root collation |
| 20 | 4 | Length of the collations of those locales |

The four parts follow in that order. The two of the collation are empty in a program that never compares texts.

## `.rt_zones`

The bytes that `rt_tz::pack` makes, whose layout is at the start of `crates/rt-tz/src/packed.rs`. They have `UTC` and the
zones that the program names, or every zone of the database when one of them is known only when the program runs.

## `.rt_manifest`

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | `RTMF` |
| 4 | 4 | Version of this layout, 1 |
| 8 | 8 + 8 | Place in the section and length of the manifest (`manifest.md`), JSON |
| 24 | 8 + 8 | Place and length of the bill of materials, CycloneDX 1.6 JSON |
| 40 | 8 + 8 | Place and length of the licenses, UTF-8 text |
