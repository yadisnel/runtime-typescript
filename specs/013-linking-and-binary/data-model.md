# Data model: 013 Linking and the executable

See `contracts/manifest.md`. The link input list is an ordered list of (path, kind: object, archive, crt, shared) with the
reason each entry is present, printed by `rt build --verbose`. A link has that list with the bytes of each file, the manifest and the contents of the
sections; it gives the executable, the separate debugging information when it was asked for, and the text of the manifest.
