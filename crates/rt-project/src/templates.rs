//! The files of `rt new` and `rt init` (040 `contracts/templates.md`), by the path they take in the new project.

use rt_names::MANIFEST_FILE;

/// `tsconfig.json` (003 `contracts/project-config.md`).
pub const TSCONFIG: &str = include_str!("../templates/new/tsconfig.json");
/// `rt-env.d.ts` (003 `contracts/api-rt-env.md`).
pub const RT_ENV: &str = include_str!("../templates/new/rt-env.d.ts");
/// The files that rt owns in every project.
pub const NEW: [(&str, &str); 2] = [("tsconfig.json", TSCONFIG), (RT_ENV_FILE, RT_ENV)];
/// The path of the global declarations.
pub const RT_ENV_FILE: &str = "rt-env.d.ts";

/// The instructions for coding agents.
pub const AGENTS: &str = include_str!("../templates/agents/AGENTS.md");
/// What `CLAUDE.md` says: to read `AGENTS.md`.
pub const CLAUDE: &str = include_str!("../templates/agents/CLAUDE.md");
/// The servers of the Model Context Protocol, with `rt mcp`.
pub const SERVERS: &str = include_str!("../templates/agents/mcp.json");

/// The word of a template that the name of the project replaces.
const NAME: &str = "{{name}}";

/// What a project starts with.
#[derive(Clone, Copy, Debug)]
pub struct Template {
    /// Its name.
    pub name: &'static str,
    /// Its own files.
    files: &'static [(&'static str, &'static str)],
    /// The example, which goes in whole or not at all: its test needs its handler.
    example: &'static [(&'static str, &'static str)],
}

/// The template of a project that asks for none.
pub const DEFAULT: Template = Template {
    name: "minimal",
    files: &[
        (MANIFEST_FILE, include_str!("../templates/minimal/rt.toml")),
        (".gitignore", include_str!("../templates/minimal/gitignore")),
        ("README.md", include_str!("../templates/minimal/README.md")),
    ],
    example: &[
        ("src/main.ts", include_str!("../templates/minimal/main.ts")),
        ("tests/main.test.ts", include_str!("../templates/minimal/main.test.ts")),
    ],
};

/// Every template.
pub const ALL: [Template; 1] = [DEFAULT];

impl Template {
    /// The files of a project of this name; without the example when `there` says that one of its files exists.
    pub fn files(&self, name: &str, there: impl Fn(&str) -> bool) -> Vec<(&'static str, String)> {
        let agents = [("AGENTS.md", AGENTS), ("CLAUDE.md", CLAUDE), (".mcp.json", SERVERS)];
        let example = if self.example.iter().any(|(path, _)| there(path)) { &[][..] } else { self.example };
        let all = self.files.iter().chain(&NEW).chain(example).chain(&agents);
        all.map(|(path, text)| (*path, text.replace(NAME, name))).collect()
    }
}
