//! What the pages of a program send to its server: how they went and their errors.

use rt_toml::tree::Value;

use crate::manifest::Manifest;

/// The file of `std/` that this writes again, and what is in it.
const MODULE: &str = "ui/client/sent.ts";
/// The files of `std/ui/client/` that send each thing.
const ERRORS: &str = "send_errors.ts";
const VITALS: &str = "send_vitals.ts";
/// The part of the pages that send how they went when `rt.toml` does not say it.
const USUAL_SAMPLE: f64 = 0.1;
const ALL: f64 = 1.0;

/// What `rt.toml` says of the beacons.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Beacons {
    base: String,
    /// Whether there is somebody to tell of the errors.
    pub has_errors: bool,
    /// The part of the pages that send how they went; none when no page does.
    pub sample: Option<f64>,
}

impl Beacons {
    pub(crate) fn of(manifest: &Manifest) -> Self {
        let sample = match manifest.get("observability.rum.sample") {
            // The manifest takes the whole numbers from 1 on.
            Some(Value::Integer(_)) => ALL,
            Some(Value::Float(part)) => *part,
            _ => USUAL_SAMPLE,
        };
        let is_measured = manifest.get("observability.rum").is_some_and(|value| *value != Value::Boolean(false));
        Self {
            base: manifest.text("routing.base_path").trim_end_matches('/').to_owned(),
            has_errors: manifest.get("observability.errors.endpoint").is_some(),
            sample: is_measured.then_some(sample),
        }
    }

    /// The files of `std/ui/client/` that each page runs first.
    pub(crate) fn files(&self) -> Vec<&'static str> {
        let all = [(ERRORS, self.has_errors), (VITALS, self.sample.is_some())];
        all.into_iter().filter_map(|(file, is_there)| is_there.then_some(file)).collect()
    }

    /// The text of the file `path` of `std/` when this writes it.
    pub(crate) fn module(&self, path: &str) -> Option<String> {
        let sample = self.sample.unwrap_or_default();
        (path == MODULE).then(|| format!("export const base = {:?};\nexport const sample = {sample};\n", self.base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Beacons {
        let start = "[package]\nname = \"p\"\nversion = \"1.0.0\"\n";
        Beacons::of(&crate::manifest::read(&format!("{start}{text}"), 0).expect("a right manifest"))
    }

    #[test]
    fn the_pages_run_only_what_the_manifest_asks_for() {
        assert_eq!(of("").files(), Vec::<&str>::new());
        assert_eq!(of("[observability]\nrum = false\n").files(), Vec::<&str>::new());
        assert_eq!(of("[observability.errors]\nendpoint = \"https://e.example\"\n").files(), [ERRORS]);
        assert_eq!(of("[observability]\nrum = true\n").files(), [VITALS]);
    }

    #[test]
    fn the_module_has_the_base_path_and_the_sample() {
        let module = |text: &str| of(text).module(MODULE).expect("the module");
        let text = module("[routing]\nbase_path = \"/app\"\n[observability]\nrum = { sample = 0.5 }\n");
        assert_eq!(text, "export const base = \"/app\";\nexport const sample = 0.5;\n");
        let samples = ["rum = true", "rum = { sample = 1 }"].map(|rum| of(&format!("[observability]\n{rum}\n")).sample);
        assert_eq!(samples, [Some(USUAL_SAMPLE), Some(ALL)]);
        assert_eq!(of("").module("ui/client/start.ts"), None);
    }
}
