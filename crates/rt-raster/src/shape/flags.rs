//! Sets of flags in a number, in place of `bitflags`.

/// Declares a structure whose constants are flags of a number.
macro_rules! flags {
    ($(#[$outer:meta])* pub struct $name:ident: $number:ty {
        $($(#[$inner:meta])* const $flag:ident = $value:expr;)*
    }) => {
        $(#[$outer])*
        pub struct $name($number);

        #[allow(dead_code)]
        impl $name {
            $($(#[$inner])* pub const $flag: Self = Self($value);)*

            /// No flag.
            pub const fn empty() -> Self {
                Self(0)
            }

            /// Whether there is no flag.
            pub const fn is_empty(&self) -> bool {
                self.0 == 0
            }

            /// The number.
            pub const fn bits(&self) -> $number {
                self.0
            }

            /// Whether all the flags of `other` are here.
            pub const fn contains(&self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }

            /// Puts the flags of `other` here, or takes them away.
            pub fn set(&mut self, other: Self, is_here: bool) {
                self.0 = if is_here { self.0 | other.0 } else { self.0 & !other.0 };
            }
        }

        impl std::ops::BitOr for $name {
            type Output = Self;

            fn bitor(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        }

        impl std::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, other: Self) {
                self.0 |= other.0;
            }
        }
    };
}

pub(crate) use flags;
