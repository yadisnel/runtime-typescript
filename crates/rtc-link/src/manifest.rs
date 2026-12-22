//! The build manifest (`contracts/manifest.md`): what the executable says about its own build.

use rt_json_core::{Number, Object, Value};
use rt_names::Target;

use crate::inputs::Libc;

/// The kind of build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `rt dev`, `rt run` and `rt build` without `--release`.
    Development,
    /// `rt build --release`.
    Release,
}

/// The code generator of the application's objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// 012.
    Cranelift,
    /// 052.
    Llvm,
}

/// The fields of the manifest.
#[derive(Clone, Debug)]
pub struct Manifest {
    /// `name` of `rt.toml`.
    pub name: String,
    /// `version` of `rt.toml`.
    pub version: String,
    /// The version of the toolchain.
    pub rt: String,
    /// The version of the ABI (010).
    pub abi: u32,
    /// The target.
    pub target: Target,
    /// The C library.
    pub libc: Libc,
    /// The kind of build.
    pub mode: Mode,
    /// The code generator.
    pub backend: Backend,
    /// The build id of the ELF note ([`crate::link::build_id`]).
    pub build_id: [u8; crate::link::BUILD_ID_LEN],
    /// `SOURCE_DATE_EPOCH`, when it was set.
    pub source_date: Option<u64>,
    /// The bytes of `rt.lock`, when the project has one.
    pub lock: Option<Vec<u8>>,
    /// The build features that are on.
    pub features: Vec<String>,
    /// The hashes of the server functions (044).
    pub functions: Vec<String>,
}

impl Manifest {
    /// The manifest as JSON, the same in `.rt_manifest` and in `dist/build.json`.
    #[must_use]
    pub fn json(&self) -> String {
        let mode = match self.mode {
            Mode::Development => "development",
            Mode::Release => "release",
        };
        let backend = match self.backend {
            Backend::Cranelift => "cranelift",
            Backend::Llvm => "llvm",
        };
        let text = |value: &str| Value::String(value.to_owned());
        let list = |values: &[String]| Value::Array(values.iter().map(|value| text(value)).collect());
        let lock = self.lock.as_ref().map(|bytes| crate::hex(&rt_blake3::hash(bytes)));
        let fields: [(&str, Value); 13] = [
            ("name", text(&self.name)),
            ("version", text(&self.version)),
            ("rt", text(&self.rt)),
            ("abi", integer(u64::from(self.abi))),
            ("target", text(self.target.name)),
            ("libc", text(self.libc.name())),
            ("mode", text(mode)),
            ("backend", text(backend)),
            ("build_id", text(&crate::hex(&self.build_id))),
            ("source_date", self.source_date.map_or(Value::Null, integer)),
            ("lock_hash", lock.map_or(Value::Null, Value::String)),
            ("features", list(&self.features)),
            ("functions", list(&self.functions)),
        ];
        json(fields.into_iter().collect())
    }
}

pub(crate) fn integer(value: u64) -> Value {
    Value::Number(i64::try_from(value).map_or(Number::UInt(value), Number::Int))
}

/// The text of an object whose numbers are integers and whose depth is fixed, which always has one.
pub(crate) fn json(object: Object) -> String {
    rt_json_core::to_string(&Value::Object(object)).expect("integers and a fixed depth")
}
