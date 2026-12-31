//! The npm packages in the report of a migration.

use rt_migrate::{File, Migrated, express, next, remix};

fn packages(migrate: fn(&[File]) -> Migrated, files: &[(&str, &str)]) -> String {
    let file = |(path, text): &(&str, &str)| File { path: (*path).to_owned(), text: (*text).to_owned() };
    let report = migrate(&files.iter().map(file).collect::<Vec<_>>()).report.markdown();
    report.split_once("\n## Packages\n\n").map_or_else(String::new, |(_, list)| list.to_owned())
}

const START: &str = "rt does not use npm packages, and the new project still imports these:\n\n";
const NOTHING: &str = "rt has no module for it: look for a package of the registry of rt, or call a crate (`crate:`) or a C library (`c:`)";

#[test]
fn each_package_has_its_files_and_what_to_use() {
    let files = [
        ("lib/a.ts", "import sharp from \"sharp\";\nimport { z } from \"zod\";\nexport const a = [sharp, z];\n"),
        (
            "lib/b.ts",
            "export { format } from \"date-fns/format\";\nexport * from \"zod\";\nexport { a } from \"./a\";\n",
        ),
    ];
    let expected = format!(
        "{START}- `date-fns` in `src/lib/b.ts`: use rt:time\n- `sharp` in `src/lib/a.ts`: {NOTHING}\n\
         - `zod` in `src/lib/a.ts`, `src/lib/b.ts`: use rt:validate\n"
    );
    assert_eq!(packages(next::migrate, &files), expected);
    let app = [(
        "src/index.ts",
        "import express from \"express\";\nimport sharp from \"sharp\";\nconst app = express();\nsharp(app);\n",
    )];
    assert_eq!(packages(express::migrate, &app), format!("{START}- `sharp` in `src/app.ts`: {NOTHING}\n"));
}

#[test]
fn a_package_that_nothing_imports_any_more_is_not_there() {
    let app = [(
        "src/index.ts",
        "import express from \"express\";\nimport helmet from \"helmet\";\nconst app = express();\napp.use(helmet());\n",
    )];
    assert_eq!(packages(express::migrate, &app), "");
    let island = [("app/lib/a.ts", "import { useFetcher } from \"@remix-run/react\";\nexport const a = useFetcher;\n")];
    assert_eq!(packages(remix::migrate, &island), "");
}
