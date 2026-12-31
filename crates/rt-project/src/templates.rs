//! The files of `rt new` and `rt init` (`contracts/templates.md`), by the path they take in the new project.

use rt_names::MANIFEST_FILE;

/// `tsconfig.json` (`contracts/project-config.md`).
pub const TSCONFIG: &str = include_str!("../templates/new/tsconfig.json");
/// `rt-env.d.ts` (`contracts/api-rt-env.md`).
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

const ADD_ISLAND: &str = include_str!("../templates/skills/rt-add-island.md");
const ADD_MIGRATION: &str = include_str!("../templates/skills/rt-add-migration.md");
const ADD_MODULE: &str = include_str!("../templates/skills/rt-add-module.md");
const ADD_ROUTE: &str = include_str!("../templates/skills/rt-add-route.md");
const ADD_SERVER_FUNCTION: &str = include_str!("../templates/skills/rt-add-server-function.md");
const FIX_DIAGNOSTICS: &str = include_str!("../templates/skills/rt-fix-diagnostics.md");
/// The skills for coding agents, in the folders where they look for them. rt owns these files.
pub const SKILLS: [(&str, &str); 12] = [
    (".agents/skills/rt-add-island/SKILL.md", ADD_ISLAND),
    (".agents/skills/rt-add-migration/SKILL.md", ADD_MIGRATION),
    (".agents/skills/rt-add-module/SKILL.md", ADD_MODULE),
    (".agents/skills/rt-add-route/SKILL.md", ADD_ROUTE),
    (".agents/skills/rt-add-server-function/SKILL.md", ADD_SERVER_FUNCTION),
    (".agents/skills/rt-fix-diagnostics/SKILL.md", FIX_DIAGNOSTICS),
    (".claude/skills/rt-add-island/SKILL.md", ADD_ISLAND),
    (".claude/skills/rt-add-migration/SKILL.md", ADD_MIGRATION),
    (".claude/skills/rt-add-module/SKILL.md", ADD_MODULE),
    (".claude/skills/rt-add-route/SKILL.md", ADD_ROUTE),
    (".claude/skills/rt-add-server-function/SKILL.md", ADD_SERVER_FUNCTION),
    (".claude/skills/rt-fix-diagnostics/SKILL.md", FIX_DIAGNOSTICS),
];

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
        ("Dockerfile", include_str!("../templates/minimal/Dockerfile")),
    ],
    example: &[
        ("src/main.ts", include_str!("../templates/minimal/main.ts")),
        ("tests/main.test.ts", include_str!("../templates/minimal/main.test.ts")),
    ],
};

/// An HTTP API with a database.
const API: Template = Template {
    name: "api",
    files: &[
        (MANIFEST_FILE, include_str!("../templates/api/rt.toml")),
        (".gitignore", include_str!("../templates/api/gitignore")),
        ("README.md", include_str!("../templates/api/README.md")),
        ("Dockerfile", include_str!("../templates/api/Dockerfile")),
    ],
    example: &[
        ("src/config.ts", include_str!("../templates/api/config.ts")),
        ("src/middleware.ts", include_str!("../templates/api/middleware.ts")),
        ("src/routes/index.ts", include_str!("../templates/api/index.ts")),
        ("src/routes/api/health.ts", include_str!("../templates/api/health.ts")),
        ("src/routes/api/items/[id].ts", include_str!("../templates/api/item.ts")),
        ("migrations/0001_init.sql", include_str!("../templates/api/0001_init.sql")),
        ("tests/items.test.ts", include_str!("../templates/api/items.test.ts")),
    ],
};

/// Pages with their server functions, over the API and its database.
const FULLSTACK: Template = Template {
    name: "fullstack",
    files: &[
        (MANIFEST_FILE, include_str!("../templates/api/rt.toml")),
        (".gitignore", include_str!("../templates/api/gitignore")),
        ("README.md", include_str!("../templates/fullstack/README.md")),
        ("Dockerfile", include_str!("../templates/api/Dockerfile")),
    ],
    example: &[
        ("src/config.ts", include_str!("../templates/api/config.ts")),
        ("src/middleware.ts", include_str!("../templates/api/middleware.ts")),
        ("src/routes/_layout.tsx", include_str!("../templates/fullstack/_layout.tsx")),
        ("src/routes/index.tsx", include_str!("../templates/fullstack/index.tsx")),
        ("src/routes/api/health.ts", include_str!("../templates/api/health.ts")),
        ("src/routes/api/items/[id].ts", include_str!("../templates/api/item.ts")),
        ("src/components/Counter.tsx", include_str!("../templates/fullstack/Counter.tsx")),
        ("src/server/items.server.ts", include_str!("../templates/fullstack/items.server.ts")),
        ("assets/logo.svg", include_str!("../templates/fullstack/logo.svg")),
        ("assets/global.css", include_str!("../templates/fullstack/global.css")),
        ("migrations/0001_init.sql", include_str!("../templates/api/0001_init.sql")),
        ("tests/items.test.ts", include_str!("../templates/api/items.test.ts")),
        ("tests/pages.test.ts", include_str!("../templates/fullstack/pages.test.ts")),
    ],
};

/// The template of `rt module new` that asks for none.
pub const HEXAGONAL: &str = "hexagonal";

/// The templates of `rt module new`: each with its files, by their paths in the new module.
pub const MODULES: [(&str, &[(&str, &str)]); 2] = [
    (
        HEXAGONAL,
        &[
            (MANIFEST_FILE, include_str!("../templates/module/hexagonal/rt.toml")),
            ("src/domain/item.ts", include_str!("../templates/module/hexagonal/item.ts")),
            ("src/application/items.ts", include_str!("../templates/module/hexagonal/items.ts")),
            (
                "src/infrastructure/memory-item-store.ts",
                include_str!("../templates/module/hexagonal/memory-item-store.ts"),
            ),
            ("src/mod.ts", include_str!("../templates/module/hexagonal/mod.ts")),
            ("src/testing.ts", include_str!("../templates/module/hexagonal/testing.ts")),
            ("tests/items.test.ts", include_str!("../templates/module/hexagonal/items.test.ts")),
        ],
    ),
    (
        "plain",
        &[
            (MANIFEST_FILE, include_str!("../templates/module/plain/rt.toml")),
            ("src/greet.ts", include_str!("../templates/module/plain/greet.ts")),
            ("src/mod.ts", include_str!("../templates/module/plain/mod.ts")),
            ("src/testing.ts", include_str!("../templates/module/plain/testing.ts")),
            ("tests/greet.test.ts", include_str!("../templates/module/plain/greet.test.ts")),
        ],
    ),
];

/// The files of a module of this name; nothing for a template that does not exist.
#[must_use]
pub fn module(template: &str, name: &str) -> Option<Vec<(&'static str, String)>> {
    let (_, files) = MODULES.iter().find(|(known, _)| *known == template)?;
    Some(files.iter().map(|(path, text)| (*path, text.replace(NAME, name))).collect())
}

/// Every template.
pub const ALL: [Template; 3] = [DEFAULT, API, FULLSTACK];

impl Template {
    /// The files of a project of this name; without the example when `there` says that one of its files exists.
    pub fn files(&self, name: &str, there: impl Fn(&str) -> bool) -> Vec<(&'static str, String)> {
        let agents = [("AGENTS.md", AGENTS), ("CLAUDE.md", CLAUDE), (".mcp.json", SERVERS)];
        let example = if self.example.iter().any(|(path, _)| there(path)) { &[][..] } else { self.example };
        let all = self.files.iter().chain(&NEW).chain(example).chain(&agents).chain(&SKILLS);
        // The executable has the name without its scope, and so have the image, the files and the titles.
        let named = |path: &str| if path == MANIFEST_FILE { name } else { rt_pkg::name::parts(name).1 };
        all.map(|(path, text)| (*path, text.replace(NAME, named(path)))).collect()
    }
}
