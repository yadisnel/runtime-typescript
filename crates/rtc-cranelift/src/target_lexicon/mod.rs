//! LLVM target triple types.

mod data_model;
mod parse_error;
mod targets;
mod triple;
pub(crate) use self::triple::triple;

pub use self::data_model::{CDataModel, Size};
pub use self::parse_error::ParseError;
pub use self::targets::{
    Aarch64Architecture, Architecture, ArmArchitecture, BinaryFormat, CleverArchitecture,
    CustomVendor, DeploymentTarget, Environment, Mips32Architecture, Mips64Architecture,
    OperatingSystem, Riscv32Architecture, Riscv64Architecture, Vendor, X86_32Architecture,
};
pub use self::triple::{CallingConvention, Endianness, PointerWidth, Triple};
