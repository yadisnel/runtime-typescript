//! The command-line tool `rt` (040). For now it holds the files that `rt new` writes into a project: `tsconfig.json`
//! with the options of 003's project contract, and `rt-env.d.ts` with the global declarations of rt (D-016, D-017).

#![forbid(unsafe_code)]

pub mod analysis;
pub mod args;
pub mod cmd;
pub mod commands;
pub mod disk;
pub mod manifest;
pub mod pool;
pub mod project;
pub mod schema;

/// The templates of `rt new`, by the path they take in the new project.
pub mod templates {
    /// `tsconfig.json` (003 `contracts/project-config.md`).
    pub const TSCONFIG: &str = include_str!("../templates/new/tsconfig.json");
    /// `rt-env.d.ts` (003 `contracts/api-rt-env.md`).
    pub const RT_ENV: &str = include_str!("../templates/new/rt-env.d.ts");
    /// Every template with its path in the project.
    pub const NEW: [(&str, &str); 2] = [("tsconfig.json", TSCONFIG), ("rt-env.d.ts", RT_ENV)];
}
