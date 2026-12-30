//! Where the files of the old project go.

/// What a file of the old project is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A page of the App Router.
    Page,
    /// What goes around the pages of its folder.
    Layout,
    /// A `route.ts`, which exports a function for each method.
    Route,
    /// The `middleware.ts` of the project.
    Middleware,
    /// Any other file.
    Other,
}

/// Where a file goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub role: Role,
    /// The type of the parameters of its route; none when it has no parameter.
    pub params: Option<String>,
    /// Why the new project has no such file.
    pub left: Option<&'static str>,
}

/// The type of the parameters of the route whose folders are `segments`, as rt writes them.
pub fn params(segments: &[&str]) -> Option<String> {
    let of = |segment: &&str| {
        if let Some(rest) = segment.strip_prefix("[[...").and_then(|rest| rest.strip_suffix("]]")) {
            return Some(format!("{}?: string[]", key(rest)));
        }
        let name = segment.strip_prefix('[')?.strip_suffix(']')?;
        let rest = name.strip_prefix("...");
        Some(rest.map_or_else(|| format!("{}: string", key(name)), |rest| format!("{}: string[]", key(rest))))
    };
    let params: Vec<String> = segments.iter().filter_map(of).collect();
    (!params.is_empty()).then(|| format!("{{ {} }}", params.join("; ")))
}

/// The name of a property, between quotes when it is not one of a variable.
fn key(name: &str) -> String {
    let is_plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if is_plain { name.to_owned() } else { format!("\"{name}\"") }
}
