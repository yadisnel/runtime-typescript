/// Helper for people who are working on `VisitMut`.
///
///
/// This trait is implemented for ast nodes. If not and you need it, please file
/// an issue.
pub trait Take: Sized {
    /// Create a dummy value of this type.
    fn dummy() -> Self;
}

impl<T> Take for Box<T>
where
    T: Take,
{
    fn dummy() -> Self {
        Box::new(T::dummy())
    }
}

// swc_allocator::nightly_only!(
//     impl<T> Take for swc_allocator::boxed::Box<T>
//     where
//         T: Take,
//     {
//         fn dummy() -> Self {
//             swc_allocator::boxed::Box::new(T::dummy())
//         }
//     }

//     impl<T> Take for swc_allocator::vec::Vec<T> {
//         fn dummy() -> Self {
//             Default::default()
//         }
//     }
// );
