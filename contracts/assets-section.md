# Contract: the section `.rt_assets`

The compiler (`crates/rtc-assets/src/section.rs`) writes it and the program (`crates/rt-std-assets/src/embedded.rs`)
reads it. Every number has 32 bits, little-endian, so a section has at most 4 GiB; one that would have more is
`build::assets-too-large`.

| Place | Bytes | What it is |
| --- | --- | --- |
| 0 | 8 | `rtassets` |
| 8 | 4 | The version of the format: 1 |
| 12 | 4 | How many assets there are |
| 16 | 44 each | The index, in the order of the bytes of the names |
| after the index | the rest | What the index points to |

An entry of the index has five ranges and its flags. A range is a place, counted from the start of the section, and a
length: the name after `/_a/`, the value of `Content-Type`, the bytes, the bytes in gzip and the bytes in brotli.

| Flag | Meaning |
| --- | --- |
| 1 | The bytes and the variants are files of `dist/<app>.assets/`: their ranges only have the lengths |
| 2 | There is a gzip variant |
| 4 | There is a brotli variant |

In the folder, the variants have the name of the asset with `.gz` or `.br` after it. A variant exists only when it has
fewer bytes than the asset, and never for a format that is already compressed, such as PNG, JPEG, WebP, AVIF or WOFF2.

A program refuses a section with another version.

The section `.rt_pages` has the same form. The name of an entry is the path of a page, or `//host/path` for a
route of one host, and no page is on disk. In the place of the `Content-Type` it has lines: the tag of the content, the
sources of its scripts in the policy, those of its styles, and then the name and the value of each header.
