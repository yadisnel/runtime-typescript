# Contract: the sections of rt

The sections that rt adds to an executable. All are read-only and stay with `--strip`. The numbers are little-endian.

| Section | Contents | Written by |
| --- | --- | --- |
| `.rt_assets` | Embedded assets, at most 4 GiB (045) | The object of rt |
| `.rt_pages` | Prerendered pages (043) | The object of rt |
| `.rt_routes` | Route table (033) | The object of rt |
| `.rt_fn` | Table of server functions (044) | The object of rt |
| `.rt_manifest` | Manifest, bill of materials and licenses | The object of rt |
| `.rt_lines` | Line tables (017) | The object of each module (012, 052) |
| `.rt_types` | Types of the collector (011) | The object of each module (012, 052) |

The object of rt is `rt-sections.o`, which `rtc-link` makes in memory. It starts each section at a multiple of 16 and
leaves out the ones without contents.

The program finds a section between the symbols `__start_<name>` and `__stop_<name>`, with the dot of the name:
`__start_.rt_types`. The linker defines them, both with the value 0 when no object has the section. It joins the pieces
of the objects in the order of the link, with zeros between them where a piece asks for an alignment.

## `rt_program_init`

The compiled program defines this function of the C calling convention, without arguments or result. `rt-start` calls it
once on each core, when its heap is ready. It calls the functions that initialize the modules, in the order of 009
FR-015.

## `.rt_manifest`

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | `RTMF` |
| 4 | 4 | Version of this layout, 1 |
| 8 | 8 + 8 | Place in the section and length of the manifest (`manifest.md`), JSON |
| 24 | 8 + 8 | Place and length of the bill of materials, CycloneDX 1.6 JSON |
| 40 | 8 + 8 | Place and length of the licenses, UTF-8 text |

## `.rt_types`

A list of types, each with these fields of 32 bits: the id (from 256 on, `kind::FIRST_PROGRAM` of 010), the size of the
object in bytes, the number of pointers, and the offset of each pointer, plus 1 when the word may hold something else
(`AMBIGUOUS` of `rt-gc`). The section is aligned to 4. A word 0 where an id should be is padding and is skipped. The same type
can be there several times, always with the same fields.
