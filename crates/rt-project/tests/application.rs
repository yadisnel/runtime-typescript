//! The modules that an application imports for its settings:
//! each of them is in the library.

use std::path::Path;

use rt_project::disk::Disk;
use rt_project::project::Project;
use rtc_resolve::rules::{Context, ModuleRef, Root, resolve};

const PACKAGE: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";

/// What the settings make an application import, with the metrics and the traces that every one has.
const ASKED: [(&str, &[&str]); 12] = [
    ("", &[]),
    ("[observability.errors]\nendpoint = \"https://errors.example\"\n", &["rt:trace/report", "rt:trace/client_errors"]),
    ("[observability]\nrum = true\n", &["rt:metrics/vitals"]),
    ("[observability]\nrum = false\n", &[]),
    ("[observability.rum]\nsample = 0.5\n", &["rt:metrics/vitals"]),
    ("[cache]\nbackend = \"redis\"\n", &["rt:cache/redis"]),
    ("[cache]\nbackend = \"nats\"\n", &["rt:cache/nats"]),
    ("[cache]\ncdn_purge = \"https://cdn.example\"\n", &["rt:cache/purge"]),
    ("[jobs]\nleader = \"database\"\n", &["rt:http/jobs_database"]),
    ("[jobs]\nleader = \"redis\"\n", &["rt:http/jobs_redis"]),
    ("[jobs]\nleader = \"nats\"\n", &["rt:http/jobs_nats"]),
    ("[jobs]\nleader = \"local\"\n", &[]),
];

#[test]
fn the_tests_of_a_project_tell_nobody_what_they_do() {
    let cache = "[cache]\nbackend = \"redis\"\ncdn_purge = \"https://cdn.example\"\nmax_bytes = \"1MiB\"\n";
    let errors = "[observability.errors]\nendpoint = \"https://errors.example\"\n";
    let traces = "[telemetry]\notlp_endpoint = \"https://traces.example\"\n";
    let text = format!("{PACKAGE}{cache}{errors}{traces}[jobs]\nleader = \"redis\"\n");
    let alone = Project::of(Path::new("/app/rt.toml"), &text).expect("a project").alone();
    let modules = alone.context().expect("its modules").of_application;
    assert_eq!(modules, ["rt:metrics", "rt:trace/server", "rt:http/jobs_redis"]);
    assert_eq!(rt_project::settings::of(&alone.manifest), "cache.max_bytes=1048576\njobs.leader=redis\n");
}

#[test]
fn the_settings_bring_modules_that_the_library_has() {
    let toolchain = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let from = ModuleRef { root: Root::Project, path: "src/main.ts".to_owned() };
    for (settings, modules) in ASKED {
        let project = Project::of(Path::new("/app/rt.toml"), &format!("{PACKAGE}{settings}")).expect(settings);
        let context = project.context().expect(settings);
        let wanted = [&["rt:metrics", "rt:trace/server"], modules].concat();
        assert_eq!(context.of_application, wanted, "{settings}");
        let context = Context { toolchain: toolchain.display().to_string(), ..context };
        for module in wanted {
            let found = resolve(&Disk, &context, &from, module, false);
            assert!(found.is_ok(), "{module}: {found:?}");
        }
    }
    let settings = format!("{PACKAGE}[observability]\nmetrics = false\ntraces = false\n");
    let without = Project::of(Path::new("/app/rt.toml"), &settings);
    assert!(without.expect("a project").context().expect("its modules").of_application.is_empty());
}
