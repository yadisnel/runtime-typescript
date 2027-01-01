//! What a confined process can and cannot do on Linux. Each case runs in a process of its own: this
//! executable again, with the name of the case.

/// The cases need the kernel of Linux. `confine_filter` tests the filter on any machine.
#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    cases::main();
}

#[cfg(target_os = "linux")]
mod cases {
    use std::fs::{self, File};
    use std::io::Read as _;
    use std::net::TcpStream;
    use std::path::{Path, PathBuf};
    use std::process::{Command, exit};
    use std::sync::OnceLock;

    use rtc_codegen_harness::confine::{Allowed, Denied, confine, denied_in};

    /// The exit codes of a case.
    const DONE: i32 = 0;
    const REFUSED: i32 = 10;
    const DENIED: i32 = 20;
    const UNCONFINED: i32 = 30;
    const MEMORY: u64 = 1 << 30;

    /// A case: its name, what it does with the files, and the code that its process ends with.
    type Case = (&'static str, fn(&Path) -> bool, i32);

    const CASES: [Case; 15] = [
        ("read", |at| fs::read(at.join("declared.txt")).is_ok(), DONE),
        ("list", |at| fs::read_dir(at.join("folder")).is_ok(), DONE),
        ("thread", |_| std::thread::spawn(|| 1).join().is_ok(), DONE),
        ("read-other", |at| fs::read(at.join("other.txt")).is_ok(), REFUSED),
        ("read-system", |_| fs::read("/etc/passwd").is_ok(), REFUSED),
        ("list-other", |at| fs::read_dir(at).is_ok(), REFUSED),
        ("create", |at| fs::write(at.join("folder/new.txt"), "x").is_ok(), DENIED + Denied::Write as i32),
        ("write", |at| fs::write(at.join("declared.txt"), "x").is_ok(), DENIED + Denied::Write as i32),
        ("append", |at| File::options().append(true).open(at.join("declared.txt")).is_ok(), REFUSED),
        ("opened-before", |_| OPENED.get().is_some_and(|mut file| file.read(&mut [0]).is_ok()), REFUSED),
        ("remove", |at| fs::remove_file(at.join("declared.txt")).is_ok(), REFUSED),
        ("network", |_| TcpStream::connect("127.0.0.1:9").is_ok(), DENIED + Denied::Network as i32),
        ("process", |_| Command::new("/bin/true").status().is_ok(), DENIED + Denied::Process as i32),
        ("mode", |at| private(&at.join("declared.txt")), DENIED + Denied::Write as i32),
        ("memory", |_| Vec::<u8>::new().try_reserve_exact(2 << 30).is_ok(), REFUSED),
    ];

    /// A file that the process had open, as one that it gets from the program that starts it.
    static OPENED: OnceLock<File> = OnceLock::new();

    fn private(path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).is_ok()
    }

    /// Runs the case `name` over the files of `at`.
    fn run(name: &str, at: &Path) -> ! {
        let allowed =
            Allowed { files: vec![at.join("declared.txt")], folders: vec![at.join("folder")], memory: MEMORY };
        OPENED.set(File::open(at.join("other.txt")).expect("a file")).expect("the only one");
        if let Err(lack) = confine(&allowed, |denied| exit(DENIED + denied as i32)) {
            eprintln!("{lack}");
            exit(UNCONFINED);
        }
        let (_, case, _) = CASES.iter().find(|(known, ..)| *known == name).expect("a case");
        exit(if case(at) { DONE } else { REFUSED })
    }

    fn files() -> PathBuf {
        let at = std::env::temp_dir().join(format!("rt-confine-{}", std::process::id()));
        fs::create_dir_all(at.join("folder")).expect("a folder");
        for name in ["declared.txt", "other.txt"] {
            fs::write(at.join(name), name).expect("a file");
        }
        at
    }

    pub fn main() {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if let [name, at] = arguments.as_slice()
            && CASES.iter().any(|(known, ..)| known == name)
        {
            run(name, Path::new(at));
        }
        let at = files();
        let this = std::env::current_exe().expect("this executable");
        let wrong: Vec<String> = CASES
            .iter()
            .filter_map(|(name, _, expected)| {
                let status = Command::new(&this).arg(name).arg(&at).status().expect("the case runs");
                let code = status.code().or_else(|| denied_in(status).map(|denied| DENIED + denied as i32));
                (code != Some(*expected)).then(|| format!("{name}: {status}, not {expected}"))
            })
            .collect();
        fs::remove_dir_all(&at).expect("the folder goes");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        println!("confine: {} cases", CASES.len());
    }
}
