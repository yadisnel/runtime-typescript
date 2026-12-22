+++
severity = "error"
summary = "The embedded assets take more than 4 GiB."
help = "Set `[build] embed = \"none\"` in `rt.toml`, or lower `inline_max`, so the large files go next to the executable."
+++

The files of `public/` up to `inline_max` go inside the executable, which holds up to 4 GiB of them. The rest go to the
folder `dist/<name>.assets/`, which you deploy with the executable and which has no limit.

```toml
[build]
embed = "none"
```
