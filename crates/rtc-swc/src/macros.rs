//! `bitflags!`, in place of the `bitflags` crate (006 research R4): a set of flags in an integer, with the methods and
//! operators SWC's parser calls.

/// Declares a set of flags as a newtype over an integer.
#[macro_export]
macro_rules! bitflags {
    ($(
        $(#[$outer:meta])*
        $vis:vis struct $name:ident: $ty:ty {
            $(
                $(#[$inner:meta])*
                const $flag:ident = $value:expr;
            )*
        }
    )+) => {$(
        $(#[$outer])*
        $vis struct $name($ty);

        impl $name {
            $(
                $(#[$inner])*
                pub const $flag: Self = Self($value);
            )*

            /// Whether every flag of `other` is set; `const`, for the `const fn`s that ask.
            pub(crate) const fn contains(&self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
        }

        impl $crate::macros::BitFlags for $name {
            type Bits = $ty;

            fn from_bits(bits: $ty) -> Self {
                Self(bits)
            }

            fn bits(&self) -> $ty {
                self.0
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

        impl std::ops::BitAnd for $name {
            type Output = Self;

            fn bitand(self, other: Self) -> Self {
                Self(self.0 & other.0)
            }
        }

        impl std::ops::BitAndAssign for $name {
            fn bitand_assign(&mut self, other: Self) {
                self.0 &= other.0;
            }
        }

        impl std::ops::SubAssign for $name {
            fn sub_assign(&mut self, other: Self) {
                self.0 &= !other.0;
            }
        }

        impl std::ops::Not for $name {
            type Output = Self;

            fn not(self) -> Self {
                Self(!self.0)
            }
        }

        impl std::ops::Sub for $name {
            type Output = Self;

            fn sub(self, other: Self) -> Self {
                Self(self.0 & !other.0)
            }
        }
    )+};
}

/// The methods of a set of flags declared with [`bitflags!`].
pub trait BitFlags: Copy + Sized {
    /// The integer that holds the flags.
    type Bits: Copy
        + PartialEq
        + Default
        + std::ops::BitAnd<Output = Self::Bits>
        + std::ops::BitOr<Output = Self::Bits>
        + std::ops::Not<Output = Self::Bits>;

    /// The set with these bits.
    fn from_bits(bits: Self::Bits) -> Self;

    /// The flags as an integer.
    fn bits(&self) -> Self::Bits;

    /// No flag.
    fn empty() -> Self {
        Self::from_bits(Self::Bits::default())
    }

    /// Whether no flag is set.
    fn is_empty(&self) -> bool {
        self.bits() == Self::Bits::default()
    }

    /// Whether every flag of `other` is set.
    fn contains(&self, other: Self) -> bool {
        self.bits() & other.bits() == other.bits()
    }

    /// Whether a flag of `other` is set.
    fn intersects(&self, other: Self) -> bool {
        self.bits() & other.bits() != Self::Bits::default()
    }

    /// Sets the flags of `other`.
    fn insert(&mut self, other: Self) {
        *self = Self::from_bits(self.bits() | other.bits());
    }

    /// Clears the flags of `other`.
    fn remove(&mut self, other: Self) {
        *self = Self::from_bits(self.bits() & !other.bits());
    }

    /// Sets or clears the flags of `other`.
    fn set(&mut self, other: Self, value: bool) {
        if value {
            self.insert(other);
        } else {
            self.remove(other);
        }
    }

    /// The flags of both.
    #[must_use]
    fn union(self, other: Self) -> Self {
        Self::from_bits(self.bits() | other.bits())
    }

    /// The flags of `self` that `other` does not have.
    #[must_use]
    fn difference(self, other: Self) -> Self {
        Self::from_bits(self.bits() & !other.bits())
    }
}
