+++
severity = "error"
summary = "Nobody knows where a package was built."
help = "Choose a package published from a workflow, or take `require_provenance` from `[dependencies.policy]`."
+++

`require_provenance = true` accepts only packages whose build the registry checked: a workflow with an identity made the
archive from a commit that is known. `rt audit --provenance` lists the packages with their state.
