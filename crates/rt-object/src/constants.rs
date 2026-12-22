// Make macros available without import.
// This simplifies the recursive macro usage. Without it we would either need to use
// full paths in the recursive calls or import the macros manually.
#![macro_use]

/// Represents a newtype that wraps a primitive value.
///
/// This allows operations on the inner value of the newtypes.
///
/// This is also used as a bound on the endian-encoded types to automatically convert them to
/// and from newtypes if needed.
pub trait Wrap {
    /// The type of the inner value.
    type Inner;

    /// Constructs `Self` from an inner value.
    fn from_inner(inner: Self::Inner) -> Self;

    /// Consumes `self`, returning the inner value.
    fn into_inner(self) -> Self::Inner;
}

macro_rules! wrap {
    ($outer:ident, $inner:ident) => {
        impl crate::constants::Wrap for $outer {
            type Inner = $inner;
            fn into_inner(self) -> $inner {
                self.0
            }
            fn from_inner(inner: $inner) -> Self {
                Self(inner)
            }
        }
    };
    ($primitive:ident) => {
        impl crate::constants::Wrap for $primitive {
            type Inner = $primitive;
            fn into_inner(self) -> $primitive {
                self
            }
            fn from_inner(inner: $primitive) -> Self {
                inner
            }
        }
    };
}

wrap!(u8);
wrap!(u16);
wrap!(u32);
wrap!(u64);
wrap!(usize);
wrap!(i16);
wrap!(i32);
wrap!(i64);

/// Define a set of related constant definitions, such as for an architecture.
///
/// Defines a struct with method `names` that returns a `struct Names` containing
/// fields set to the given definitions. The caller should have defined `struct Names`
/// with matching fields.
///
/// An optional parent struct can be specified to inherit definitions via `next` chaining.
/// For example, if `Base` is the parent then `consts name: type = { ... };` is expanded
/// similar to `constant_names!(name: type = Base::names_value().name + { ... })`.
/// The parent is often a set of constant definitions that are common to all architectures.
///
/// Usage:
/// ```text
/// names! {
///     struct Base;             // or: struct Arch(Base);
///     // Anonymous inline definitions.
///     consts name: type = { ... }; // Uses constant_names!()
///     flags name: type = { ... }; // Uses flag_names!()
///     // Reference constants defined elsewhere.
///     consts name = VAR;
///     flags name = VAR;
///     // Define module-level VAR and reference it. Optional doc comments and visibility.
///     /// Doc comment.
///     consts name = pub VAR: type = { ... };
///     flags name = VAR: type = { ... };
/// }
/// ```
macro_rules! names {
    ($(#[$meta:meta])* struct $struct:ident$(($parent:ident))?;
        $(
            $(#[$varname_meta:meta])*
            $kind:ident $method:ident
                $(= $vis:vis $varname:ident)?
                $(: $outer:ident$(($inner:ident))? = $body:tt)?;
        )*
    ) => {


        // Emit module-level statics for named inlines.
        names! { @statics ($($parent)?) $(
            $kind $method ($(#[$varname_meta])*) ($($vis $varname)?) ($($outer $($inner)?)?) ($($body)?)
        )* }

        // Emit module-level constants.
        $(names! { @consts $kind ($($outer $($inner)?)?) ($($body)?) })*
    };

    // Struct methods returning anonymous ConstantNames/FlagNames static.
    (@impl_methods $parent:tt $($kind:ident $method:ident $varname:tt $type:tt $body:tt)*) => {
        $(names! { @impl_method $kind $method $varname $type (names!(@impl_next $method $parent)) $body })*
    };
    (@impl_method $kind:ident $method:ident ($varname:ident) $type:tt $next:tt $body:tt) => {};
    (@impl_method consts $method:ident () $type:tt $next:tt ($body:tt)) => {
        const fn $method() -> &'static crate::constants::ConstantNames<newtype!(@type $type)> {
            constant_names! { @static () NAMES $type $next $body }
            &NAMES
        }
    };
    (@impl_method flags $method:ident () $type:tt $next:tt ($body:tt)) => {
        const fn $method() -> &'static crate::constants::FlagNames<newtype!(@type $type)> {
            flag_names! { @static () NAMES $type $next $body }
            &NAMES
        }
    };

    // Module-level ConstantNames/FlagNames statics.
    (@statics $parent:tt $($kind:ident $method:ident $meta:tt $varname:tt $type:tt $body:tt)*) => {
        $(names! { @static $kind $meta $varname $type (names!(@impl_next $method $parent)) $body })*
    };
    (@static $kind:ident () () $type:tt $next:tt $body:tt) => {};
    (@static $kind:ident () $varname:tt $type:tt $next:tt ()) => {};
    (@static consts $meta:tt ($vis:vis $varname:ident) $type:tt $next:tt ($body:tt)) => {
        constant_names! { @static $meta $vis $varname $type $next $body }
    };
    (@static flags $meta:tt ($vis:vis $varname:ident) $type:tt $next:tt ($body:tt)) => {
        flag_names! { @static $meta $vis $varname $type $next $body }
    };

    // Value of `ConstantNames::next` or `FlagNames::next`.
    (@impl_next $method:ident ()) => { None };
    (@impl_next $method:ident ($parent:ident)) => { Some($parent::names_value().$method) };

    // Value of a field in `Names`.
    // - Named (reference or inline): use the module-level static directly.
    // - Anonymous inline: call the const fn that hides the local NAMES static.
    // - Neither varname nor body: invalid.
    (@ref $method:ident ($varname:ident) $body:tt) => { &$varname };
    (@ref $method:ident () ($body:tt)) => { Self::$method() };
    (@ref $method:ident () ()) => {
        compile_error!(concat!(
            "`names!`: `", stringify!($method),
            "` must specify either a body `= { ... }` or a reference `= NAME`"
        ))
    };

    // `pub const` values if required.
    (@consts $kind:tt $type:tt ()) => {};
    (@consts consts $type:tt ($body:tt)) => { constant_names! { @consts $type $body } };
    (@consts flags $type:tt ($body:tt)) => { flag_names! { @consts $type $body } };
}

/// Create a static `ConstantNames` definition, and `pub const` definitions for the values.
///
/// Usage:
/// ```text
/// constant_names!(varname: type = { NAME = value, ... });
/// ```
///
/// Extend another `ConstantNames`:
/// ```text
/// constant_names!(varname: type = NAMES + { NAME = value, ... });
/// ```
macro_rules! constant_names {
    ($(#[$meta:meta])* $vis:vis $varname:ident: $outer:ident$(($inner:ident))? = $($next:ident +)? { $($body:tt)* }) => {
        constant_names! { @static ($(#[$meta])*) $vis $varname ($outer $($inner)?) (constant_names!(@next $($next)?)) { $($body)* } }
        constant_names! { @consts ($outer $($inner)?) { $($body)* } }
    };
    (@next) => { None };
    (@next $next:ident) => { Some(&$next) };
    (@static ($(#[$meta:meta])*) $vis:vis $varname:ident $type:tt ($next:expr) {
        $($(#[$entry_meta:meta])* $name:ident = $value:expr),* $(,)?
    }) => {
    };
    (@consts $type:tt {
        $($(#[$meta:meta])* $name:ident = $value:expr),* $(,)?
    }) => {
        $($(#[$meta])* pub const $name: newtype!(@type $type) = newtype!(@value $type $value);)*
    };
}

/// Create a static `FlagNames` definition, and `pub const` definitions for the values.
///
/// Usage:
/// ```text
/// flag_names!(varname: type = { NAME = value, ... });
/// ```
///
/// Extend another `FlagNames`
/// ```text
/// flag_names!(varname: type = NAMES + { NAME = value, ... });
/// ```
///
/// Specify a subfield using a mask and a `ConstantNames` for the subfield values.
/// If a `FlagNames<T>` references a `ConstantNames<U>`, then it requires `U: From<T>`.
/// ```text
/// MASK_NAME = mask_value => NAMES,
/// ```
///
/// The mask name is optional:
/// ```text
/// _ = mask_value => NAMES,
/// ```
macro_rules! flag_names {
    ($(#[$meta:meta])* $vis:vis $varname:ident: $outer:ident$(($inner:ident))? = $($next:ident +)? { $($body:tt)* }) => {
        flag_names! { @static ($(#[$meta])*) $vis $varname ($outer $($inner)?) (flag_names!(@next $($next)?)) { $($body)* } }
        flag_names! { @consts ($outer $($inner)?) { $($body)* } }
    };
    (@next) => { None };
    (@next $next:ident) => { Some(&$next) };
    (@static ($(#[$meta:meta])*) $vis:vis $varname:ident $type:tt ($next:expr) { $($body:tt)* }) => {
    };
    (@consts $type:tt { $($body:tt)* }) => {
        flag_names! { @build_consts $type $($body)* }
    };

    // Terminal: emit the value
    (@build_static ($type:tt $next:expr) [$($bits:tt)*] [$($groups:tt)*]) => {
        crate::constants::FlagNames {
            next: $next,
            bits: &[$($bits)*],
            groups: &[$($groups)*],
        }
    };

    // Bit entry (NAME = VAL,)
    (@build_static ($type:tt $next:tt) [$($bits:tt)*] [$($groups:tt)*]
        $(#[$_meta:meta])* $name:ident = $value:expr,
        $($rest:tt)*
    ) => {
        flag_names! {
            @build_static ($type $next)
            [$($bits)* ($value, stringify!($name)),]
            [$($groups)*]
            $($rest)*
        }
    };

    // Group entry (NAME = MASK => { ... },)
    (@build_static ($type:tt $next:tt) [$($bits:tt)*] [$($groups:tt)*]
        $(#[$_meta:meta])* $name:ident = $value:expr => $entry:expr,
        $($rest:tt)*
    ) => {
        flag_names! {
            @build_static ($type $next)
            [$($bits)*]
            [$($groups)* (flag_names!(@flaggroup $value => $entry)),]
            $($rest)*
        }
    };

    // Nameless group entry (_ = MASK => { ... },)
    (@build_static ($type:tt $next:tt) [$($bits:tt)*] [$($groups:tt)*]
        $(#[$_meta:meta])* _ = $value:expr => $entry:expr,
        $($rest:tt)*
    ) => {
        flag_names! {
            @build_static ($type $next)
            [$($bits)*]
            [$($groups)* (flag_names!(@flaggroup $value => $entry)),]
            $($rest)*
        }
    };
    (@flaggroup $value:expr => $entry:expr) => {
        crate::constants::FlagGroup {
            mask: $value,
            name: |v| $entry.name(v.into()),
        }
    };

    // Terminal
    (@build_consts $type:tt) => {};

    // Bit entry (NAME = VAL,)
    (@build_consts $type:tt
        $(#[$meta:meta])* $name:ident = $value:expr,
        $($rest:tt)*
    ) => {
        $(#[$meta])* pub const $name: newtype!(@type $type) = newtype!(@value $type $value);
        flag_names! { @build_consts $type $($rest)* }
    };

    // Named group entry (NAME = MASK => { ... },)
    (@build_consts $type:tt
        $(#[$meta:meta])* $name:ident = $value:expr => $entry:expr,
        $($rest:tt)*
    ) => {
        $(#[$meta])* pub const $name: newtype!(@inner $type) = $value;
        flag_names! { @build_consts $type $($rest)* }
    };

    // Nameless group entry (_ = MASK => { ... },)
    (@build_consts $type:tt
        _ = $value:expr => $entry:expr,
        $($rest:tt)*
    ) => {
        flag_names! { @build_consts $type $($rest)* }
    };
}

macro_rules! newtype {
    ($(#[$meta:meta])* struct $outer:ident($inner:ident);) => {
        $(#[$meta])*
        #[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $outer(pub $inner);

        impl core::fmt::LowerHex for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::LowerHex::fmt(&self.0, f)
            }
        }

        impl core::fmt::UpperHex for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::UpperHex::fmt(&self.0, f)
            }
        }

        wrap!($outer, $inner);
    };

    // Newtype helpers for other macros.
    (@type ($outer:ident $inner:ident)) => { $outer };
    (@type ($type:ident)) => { $type };
    (@inner ($outer:ident $inner:ident)) => { $inner };
    (@inner ($type:ident)) => { $type };
    (@value ($outer:ident $inner:ident) $value:expr) => { $outer($value) };
    (@value ($type:ident) $value:expr) => { $value };
}

/// Define primary constant names for a newtype.
///
/// Create `$varname` using `constant_names!`, and then define `pub const $outer::NAMES`
/// and `pub fn $outer::name`, as well as `Debug` and `Display` implementations.
macro_rules! newtype_constant_names {
    // No names.
    ($outer:ident($inner:ident) = {}) => {
        newtype_constant_names!(@impl $outer($inner));

        impl core::fmt::Debug for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
    ($varname:ident: $outer:ident($inner:ident) = $($next:ident +)? { $($body:tt)+ }) => {
        constant_names!($varname: $outer($inner) = $($next +)? { $($body)+ });
        newtype_constant_names!(@impl $outer($inner));


        impl core::fmt::Debug for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
    (@impl $outer:ident($inner:ident)) => {
        impl core::fmt::Display for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

/// Define primary flag names for a newtype.
///
/// Create `$varname` using `constant_names!`, and then define `pub const $outer::NAMES`
/// as well as `Debug` and `Display` implementations.
///
/// Also implement various methods and traits that are useful for working with flags.
macro_rules! newtype_flag_names {
    // No names.
    ($outer:ident($inner:ident) = {}) => {
        newtype_flag_names!(@impl $outer($inner));

        impl core::fmt::Debug for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                if self.0 == 0 {
                    write!(f, "0")
                } else {
                    write!(f, "0x{:x}", self.0)
                }
            }
        }
    };
    ($varname:ident: $outer:ident($inner:ident) = $($next:ident +)? { $($body:tt)+ }) => {
        flag_names!($varname: $outer($inner) = $($next +)? { $($body)+ });
        newtype_flag_names!(@impl $outer($inner));


        impl core::fmt::Debug for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                if self.0 == 0 {
                    write!(f, "0")
                } else {
                    write!(f, "0x{:x}", self.0)
                }
            }
        }
    };
    (@impl $outer:ident($inner:ident)) => {
        impl core::fmt::Display for $outer {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(&self.0, f)
            }
        }

        impl core::ops::BitAnd for $outer {
            type Output = $outer;
            fn bitand(self, rhs: $outer) -> $outer {
                $outer(self.0 & rhs.0)
            }
        }

        impl core::ops::BitAndAssign for $outer {
            fn bitand_assign(&mut self, rhs: $outer) {
                self.0 &= rhs.0;
            }
        }

        impl core::ops::BitOr for $outer {
            type Output = $outer;
            fn bitor(self, rhs: $outer) -> $outer {
                $outer(self.0 | rhs.0)
            }
        }

        impl core::ops::BitOrAssign for $outer {
            fn bitor_assign(&mut self, rhs: $outer) {
                self.0 |= rhs.0;
            }
        }

        impl core::ops::BitXor for $outer {
            type Output = $outer;
            fn bitxor(self, rhs: $outer) -> $outer {
                $outer(self.0 ^ rhs.0)
            }
        }

        impl core::ops::BitXorAssign for $outer {
            fn bitxor_assign(&mut self, rhs: $outer) {
                self.0 ^= rhs.0;
            }
        }

        impl $outer {
            /// Returns true if all bits set in `other` are set in `self`.
            pub fn contains(self, other: $outer) -> bool {
                self.0 & other.0 == other.0
            }

            /// Returns true if any bit set in `other` is set in `self`.
            pub fn intersects(self, other: $outer) -> bool {
                self.0 & other.0 != 0
            }

            /// Returns self with the specified flags set.
            pub const fn with(self, other: $outer) -> Self {
                Self(self.0 | other.0)
            }

            /// Returns self with the specified flags cleared.
            pub const fn without(self, other: $outer) -> Self {
                Self(self.0 & !other.0)
            }

            /// Set the specified flags.
            pub fn insert(&mut self, other: $outer) {
                self.0 |= other.0;
            }

            /// Clear the specified flags.
            pub fn remove(&mut self, other: $outer) {
                self.0 &= !other.0;
            }
        }
    };
}
