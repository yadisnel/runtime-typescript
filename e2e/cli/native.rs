//! A route that calls a function of a Rust crate of its project: it is built for the two architectures, and the
//! executable of this machine answers.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, done, target};
use rt_names::{LINUX_ARM64, LINUX_X64};

const MANIFEST: &str = "[package]\nname = \"gallery\"\nversion = \"0.1.0\"\n";
const CRATE: &str = "[package]\nname = \"thumbnails\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
    [dependencies]\nrt = \"0.1\"\n";
const LIBRARY: &str = "\
/// The first `width` bytes of an image.
#[rt::export(blocking)]
pub fn thumbnail(png: &[u8], width: u32) -> Vec<u8> {
    png.iter().copied().take(width as usize).collect()
}
";
const ROUTE: &str = "\
import type { Ctx } from \"rt:http\";
import { thumbnail } from \"crate:thumbnails\";

export async function POST(ctx: Ctx): Promise<Response> {
  const image = await ctx.req.arrayBuffer();
  const small = await thumbnail(new Uint8Array(image), 4);
  const shown: string[] = [];
  for (const byte of small.toUint8Array()) {
    shown.push(byte.toString());
  }
  return new Response(shown.join(\" \"));
}
";
/// Where an ELF file has its architecture, and the numbers of the two.
const MACHINE: usize = 18;
const X64: u8 = 0x3e;
const ARM64: u8 = 0xb7;

fn project(place: &Path) -> PathBuf {
    let project = place.join("gallery");
    if project.exists() {
        fs::remove_dir_all(&project).expect("the folder of the last run");
    }
    for (path, text) in [
        ("rt.toml", MANIFEST),
        ("native/thumbnails/Cargo.toml", CRATE),
        ("native/thumbnails/src/lib.rs", LIBRARY),
        ("src/routes/thumbnail.ts", ROUTE),
    ] {
        let path = project.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(path, text).expect("the file");
    }
    project
}

#[test]
fn a_route_calls_a_crate_in_both_architectures() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("native");
    let toolchain = Toolchain::install(&place);
    let project = project(&place);
    done(toolchain.rt().args(["add", "thumbnails", "--crate", "--path", "native/thumbnails"]).current_dir(&project));
    done(toolchain.rt().arg("check").current_dir(&project));
    let types = fs::read_to_string(project.join(".rt/types/crate/thumbnails.ts")).expect("the types of the crate");
    let signature = "export async function thumbnail(png: Bytes | Uint8Array, width: u32): Promise<Bytes>";
    assert!(types.contains(signature), "{types}");
    for (other, machine) in [(LINUX_X64, X64), (LINUX_ARM64, ARM64)] {
        if other.name != target().name {
            toolchain.add(other);
        }
        let folder = format!("dist-{}", other.name);
        done(toolchain.rt().args(["build", "--target", other.name, "--out", &folder]).current_dir(&project));
        let executable = project.join(folder).join("gallery");
        assert_eq!(fs::read(&executable).expect("the executable")[MACHINE], machine, "{}", other.name);
        if other.name == target().name {
            let server = Server::start(&executable, &[("RT_CORES", "1")]);
            let mut client = Client::connect(server.address);
            let head = "POST /thumbnail HTTP/1.1\r\nhost: localhost\r\ncontent-length: 6\r\n\r\n";
            client.send(&[head.as_bytes(), &[137, 80, 78, 71, 13, 10]].concat());
            let answer = client.answer();
            assert_eq!((answer.status, answer.body.as_str()), (200, "137 80 78 71"));
        }
    }
}
