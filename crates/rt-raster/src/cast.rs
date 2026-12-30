//! The bits of a number, or of several, as another type of the same size.

use crate::skia::wide::{f32x4, f32x8, i32x4, i32x8, u32x4, u32x8};

/// A type whose bits are read as `To`.
pub trait Cast<To> {
    /// The same bits as a `To`.
    fn cast_to(self) -> To;
}

/// The bits of `from` as another type.
#[inline]
pub fn cast<A: Cast<B>, B>(from: A) -> B {
    from.cast_to()
}

macro_rules! numbers {
    ($($from:ident => $to:ident: $read:expr;)*) => {$(
        impl Cast<$to> for $from {
            #[inline]
            fn cast_to(self) -> $to {
                $read(self)
            }
        }
    )*};
}

numbers! {
    f32 => u32: f32::to_bits;
    u32 => f32: f32::from_bits;
    i32 => u32: i32::cast_unsigned;
    u32 => i32: u32::cast_signed;
    f32 => i32: |n: f32| n.to_bits().cast_signed();
    i32 => f32: |n: i32| f32::from_bits(n.cast_unsigned());
}

/// The numbers of a vector, and the vectors with the same bits.
macro_rules! vectors {
    ($($number:ident $four:ident $eight:ident => $($to_four:ident $to_eight:ident),*;)*) => {$(
        impl Cast<$four> for [$number; 4] {
            #[inline]
            fn cast_to(self) -> $four {
                $four(self)
            }
        }

        impl Cast<[$number; 4]> for $four {
            #[inline]
            fn cast_to(self) -> [$number; 4] {
                self.0
            }
        }

        impl Cast<$eight> for [$number; 8] {
            #[inline]
            fn cast_to(self) -> $eight {
                let [a, b, c, d, e, f, g, h] = self;
                $eight($four([a, b, c, d]), $four([e, f, g, h]))
            }
        }

        impl Cast<[$number; 8]> for $eight {
            #[inline]
            fn cast_to(self) -> [$number; 8] {
                let ([a, b, c, d], [e, f, g, h]) = (self.0.0, self.1.0);
                [a, b, c, d, e, f, g, h]
            }
        }

        $(
            impl Cast<$to_four> for $four {
                #[inline]
                fn cast_to(self) -> $to_four {
                    $to_four(self.0.map(cast))
                }
            }

            impl Cast<$to_eight> for $eight {
                #[inline]
                fn cast_to(self) -> $to_eight {
                    $to_eight(cast(self.0), cast(self.1))
                }
            }
        )*
    )*};
}

vectors! {
    f32 f32x4 f32x8 => i32x4 i32x8, u32x4 u32x8;
    i32 i32x4 i32x8 => f32x4 f32x8, u32x4 u32x8;
    u32 u32x4 u32x8 => f32x4 f32x8, i32x4 i32x8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_its_bits() {
        assert_eq!(cast::<f32, u32>(1.0), 0x3f80_0000);
        assert_eq!(cast::<i32, u32>(-1), u32::MAX);
        assert_eq!(cast::<i32, f32>(cast(-2.5_f32)).to_bits(), (-2.5_f32).to_bits());
    }

    #[test]
    fn a_vector_keeps_the_order_of_its_numbers() {
        let numbers = [1.0_f32, -2.0, 3.0, -4.0, 5.0, -6.0, 7.0, -8.0];
        let vector: f32x8 = cast(numbers);
        let bits: [u32; 8] = cast(cast::<f32x8, u32x8>(vector));
        assert_eq!(bits, numbers.map(f32::to_bits));
        let back: [f32; 8] = cast(cast::<i32x8, f32x8>(cast(vector)));
        assert_eq!(back.map(f32::to_bits), bits);
    }
}
