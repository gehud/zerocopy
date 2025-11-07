// Copyright 2025 The Fuchsia Authors
//
// Licensed under the 2-Clause BSD License <LICENSE-BSD or
// https://opensource.org/license/bsd-2-clause>, Apache License, Version 2.0
// <LICENSE-APACHE or https://www.apache.org/licenses/LICENSE-2.0>, or the MIT
// license <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your option.
// This file may not be copied, modified, or distributed except according to
// those terms.

// TODO: Remove
#![allow(
    missing_copy_implementations,
    missing_docs,
    missing_debug_implementations,
    unused,
    clippy::undocumented_unsafe_blocks,
    clippy::missing_safety_doc,
    clippy::todo
)]

use core::{
    convert::Infallible as Never,
    marker::PhantomData,
    mem::MaybeUninit,
    ops::{Deref, DerefMut},
    ptr::{addr_of_mut, NonNull},
};

#[derive(Copy, Clone, Debug)]
pub enum Uninit {}

#[derive(Copy, Clone, Debug)]
pub enum Init {}

pub unsafe trait Foo {
    type Uninit;
    type Init;
}

macro_rules! impl_foo_for_primitive {
    ($($ty:ty),*) => {
        $(
            unsafe impl Foo for $ty {
                type Uninit = Uninit;
                type Init = Init;
            }
        )*
    };
}

impl_foo_for_primitive!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64, char, bool
);

macro_rules! impl_foo_for_tuple {
    ($(($($tyvar:ident),* $(,)?)),*) => {
        $(
            unsafe impl<$($tyvar: Foo),*> Foo for ($($tyvar,)*) {
                type Uninit = ($($tyvar::Uninit,)*);
                type Init = ($($tyvar::Init,)*);
            }
        )*
    };
}

impl_foo_for_tuple!(
    (A,),
    (A, B),
    (A, B, C),
    (A, B, C, D),
    (A, B, C, D, E),
    (A, B, C, D, E, F),
    (A, B, C, D, E, F, G),
    (A, B, C, D, E, F, G, H),
    (A, B, C, D, E, F, G, H, I),
    (A, B, C, D, E, F, G, H, I, J),
    (A, B, C, D, E, F, G, H, I, J, K),
    (A, B, C, D, E, F, G, H, I, J, K, L)
);

unsafe impl<T: Foo> Foo for [T] {
    type Uninit = T::Uninit;
    type Init = T::Init;
}

unsafe impl<T: Foo, const N: usize> Foo for [T; N] {
    type Uninit = T::Uninit;
    type Init = T::Init;
}

// TODO: Does this need to be invariant in `'a` in order to prevent smuggling/swapping?
pub struct PartiallyUninit<'a, T: ?Sized, I> {
    // NOTE: We use `NonNull<T>` instead of `&'a mut MaybeUninit<T>` because
    // `MaybeUninit<T>` requires `T: Sized`.
    ptr: NonNull<T>,
    _marker: PhantomData<&'a I>,
}

impl<'a, T: ?Sized, I> PartiallyUninit<'a, T, I> {
    unsafe fn new(ptr: NonNull<T>) -> PartiallyUninit<'a, T, I> {
        PartiallyUninit { ptr, _marker: PhantomData }
    }

    unsafe fn assume_init<J>(self) -> PartiallyUninit<'a, T, J> {
        PartiallyUninit { ptr: self.ptr, _marker: PhantomData }
    }

    fn reborrow<'b>(&'b mut self) -> PartiallyUninit<'b, T, I> {
        unsafe { PartiallyUninit::new(self.ptr) }
    }

    #[inline(always)]
    pub fn init_field<const NAME_HASH: u128, FieldInitOut>(
        p: Self,
        init: impl for<'b> FnOnce(
            PartiallyUninit<'b, T::Type, T::FieldInit<I>>,
        ) -> PartiallyUninit<'b, T::Type, FieldInitOut>,
    ) -> PartiallyUninit<'a, T, T::Overwrite<I, FieldInitOut>>
    where
        I: Tuple,
        T: HasField<NAME_HASH>,
    {
        let field_ptr = T::project(p.ptr);
        let _ = init(unsafe { PartiallyUninit::new(field_ptr) });

        unsafe { p.assume_init() }
    }
}

impl<'a, const N: usize, T, I> PartiallyUninit<'a, [T; N], I> {
    #[inline(always)]
    pub fn as_slice(self) -> PartiallyUninit<'a, [T], I> {
        unsafe { PartiallyUninit::new(NonNull::slice_from_raw_parts(self.ptr.cast(), N)) }
    }
}

impl<'a, T, I> PartiallyUninit<'a, [T], I> {
    #[inline(always)]
    pub fn len(self) -> usize {
        self.ptr.len()
    }
}

impl<'a, T: ?Sized + Foo> PartiallyUninit<'a, T, T::Uninit> {
    // NOTE: It's fine to have this take a `self` receiver rather than `p: Self`
    // because the initialization type is `T::Uninit`, so this won't `Deref`.
    #[inline(always)]
    pub fn init(self, t: T) -> PartiallyUninit<'a, T, T::Init>
    where
        T: Sized,
    {
        unsafe { self.ptr.write(t) };
        unsafe { self.assume_init() }
    }
}

impl<'a, T: ?Sized + Foo> PartiallyUninit<'a, T, T::Init> {
    #[inline(always)]
    #[must_use]
    pub fn into_mut(mut p: Self) -> &'a mut T {
        unsafe { p.ptr.as_mut() }
    }
}

impl<'a, T: ?Sized + Foo> Deref for PartiallyUninit<'a, T, T::Init> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        unsafe { self.ptr.as_ref() }
    }
}

impl<'a, T: ?Sized + Foo> DerefMut for PartiallyUninit<'a, T, T::Init> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        unsafe { self.ptr.as_mut() }
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Bar {
    baz: u8,
    blah: u16,
}

unsafe impl Foo for Bar {
    type Uninit = (<u8 as Foo>::Uninit, <u16 as Foo>::Uninit);
    type Init = (<u8 as Foo>::Init, <u16 as Foo>::Init);
}

#[doc(hidden)]
pub trait HasField<const NAME_HASH: u128> {
    type Type;
    // Given an initialization of the entire outer type, extract the
    // initialization of just this field.
    type FieldInit<OuterInit: Tuple>;
    // Given an original initialization of the entire outer type and a new
    // initialization of just this field, produce a new initialization of the
    // entire outer type.
    type Overwrite<OuterInit: Tuple, This>;

    fn project(outer: NonNull<Self>) -> NonNull<Self::Type>;
}

impl HasField<{ macro_util::hash_field_name("baz") }> for Bar {
    type Type = u8;
    type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
    type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

    fn project(outer: NonNull<Self>) -> NonNull<Self::Type> {
        unsafe { NonNull::new_unchecked(addr_of_mut!((*outer.as_ptr()).baz)) }
    }
}

impl HasField<{ macro_util::hash_field_name("blah") }> for Bar {
    type Type = u16;
    type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
    type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

    fn project(outer: NonNull<Self>) -> NonNull<Self::Type> {
        unsafe { NonNull::new_unchecked(addr_of_mut!((*outer.as_ptr()).blah)) }
    }
}

#[macro_export]
#[doc(hidden)]
macro_rules! init_field {
    // Distinguish between a closure and a value by matching on the closure
    // literal syntax. It'd be ideal to instead support this via trait, but I've
    // been unable to get that to work. Here's a (minified) example of the
    // failure:
    // https://play.rust-lang.org/?version=stable&mode=debug&edition=2024&gist=cf37f1bb738aeae864f3c444fd24ac08
    ($p:tt . $field:tt, move |$pp:ident $(: $ty:ty)?| $body:expr) => {
        init_field!(@inner $p . $field, move |$pp $(: $ty)?| $body)
    };
    ($p:tt . $field:tt, |$pp:ident $(: $ty:ty)?| $body:expr) => {
        init_field!(@inner $p . $field, |$pp $(: $ty)?| $body)
    };
    ($p:tt . $field:tt, $val:expr) => {
        init_field!(@inner $p . $field, move |p| PartiallyUninit::init(p, $val))
    };

    (@inner $p:tt . $field:ident, $init:expr) => {
        PartiallyUninit::init_field::<{ $crate::init::macro_util::hash_field_name(stringify!($field)) }, _>(
            $p, $init,
        )
    };
    (@inner $p:tt . $field:literal, $init:expr) => {
        PartiallyUninit::init_field::<$field, _>(
            $p, $init,
        )
    };
}

fn init_slice<'b, T: Foo, I, O>(
    p: PartiallyUninit<'b, [T], I>,
    mut next: impl for<'a> FnMut(
        PartiallyUninit<'a, T, I>,
        PartiallyUninit<'b, [T], O>,
    ) -> PartiallyUninit<'a, T, O>,
) -> PartiallyUninit<'b, [T], O> {
    let data = p.ptr.cast::<T>();
    let len = p.ptr.len();

    for i in 0..len {
        let prefix = unsafe { PartiallyUninit::new(NonNull::slice_from_raw_parts(data, i)) };
        let cur = unsafe { p.ptr.get_unchecked_mut(i) };
        let cur = unsafe { PartiallyUninit::new(cur) };
        let _ = next(cur, prefix);
    }

    unsafe { p.assume_init() }
}

fn init_array<'b, const N: usize, T: Foo, I, O>(
    p: PartiallyUninit<'b, [T; N], I>,
    mut next: impl for<'a> FnMut(
        PartiallyUninit<'a, T, I>,
        PartiallyUninit<'b, [T], O>,
    ) -> PartiallyUninit<'a, T, O>,
) -> PartiallyUninit<'b, [T; N], O> {
    let ptr = p.ptr;
    init_slice(p.as_slice(), next);
    unsafe { PartiallyUninit::new(ptr) }
}

#[inline(always)]
pub fn init<T: Foo>(
    uninit: &mut MaybeUninit<T>,
    init: impl for<'a> FnOnce(PartiallyUninit<'a, T, T::Uninit>) -> PartiallyUninit<'a, T, T::Init>,
) -> &mut T {
    PartiallyUninit::into_mut(init(unsafe {
        PartiallyUninit::new(NonNull::from(&mut *uninit).cast())
    }))
}

#[test]
fn test_init() {
    let mut uninit = MaybeUninit::<(u8, Bar)>::uninit();
    let tuple = init(&mut uninit, |p| {
        let p = init_field!(p.0, 0u8);
        init_field!(p.1, |p| {
            let p = init_field!(p.baz, |p| p.init(1u8));
            init_field!(p.blah, |p| p.init(2u16))
        })
    });
    assert_eq!(tuple, &(0u8, Bar { baz: 1, blah: 2 }));

    let mut uninit = MaybeUninit::<[u8; 3]>::uninit();
    let array = init(&mut uninit, |p| init_array(p, |p, prefix| p.init(prefix.len() as u8)));
    assert_eq!(array, &[0u8, 1, 2]);
}

#[doc(hidden)]
pub mod macro_util {
    // TODO: Implement a stronger hash function so we can basically just ignore
    // collisions. If users encounter collisions in practice, we can just deal
    // with it then, publish a new version, and tell them to upgrade.
    #[inline(always)]
    #[must_use]
    #[allow(clippy::as_conversions, clippy::indexing_slicing, clippy::arithmetic_side_effects)]
    pub const fn hash_field_name(field_name: &str) -> u128 {
        let field_name = field_name.as_bytes();

        // We guarantee freedom from hash collisions between any two strings of
        // length 16 or less by having the hashes of such strings be equal to
        // their value. There is still a possibility that such strings will have
        // the same value as the hash of a string of length > 16.
        if field_name.len() <= size_of::<u128>() {
            let mut bytes = [0u8; 16];

            let mut i = 0;
            while i < field_name.len() {
                bytes[i] = field_name[i];
                i += 1;
            }

            return u128::from_ne_bytes(bytes);
        };

        // An implementation of FxHasher, although returning a u128. Probably
        // not as strong as it could be, but probably more collision resistant
        // than normal 64-bit FxHasher.
        let mut hash = 0u128;
        let mut i = 0;
        while i < field_name.len() {
            // This is just FxHasher's `0x517cc1b727220a95` constant
            // concatenated back-to-back.
            const K: u128 = 0x517cc1b727220a95517cc1b727220a95;
            hash = (hash.rotate_left(5) ^ (field_name[i] as u128)).wrapping_mul(K);
            i += 1;
        }
        hash
    }
}

#[doc(hidden)]
pub use tuple::Tuple;
mod tuple {
    use core::convert::Infallible as Never;

    pub trait Tuple {
        type Index0;
        type Index1;
        type Index2;
        type Index3;
        type Index4;
        type Index5;
        type Index6;
        type Index7;
        type Index8;
        type Index9;
        type Index10;
        type Index11;

        type Replace0<X>;
        type Replace1<X>;
        type Replace2<X>;
        type Replace3<X>;
        type Replace4<X>;
        type Replace5<X>;
        type Replace6<X>;
        type Replace7<X>;
        type Replace8<X>;
        type Replace9<X>;
        type Replace10<X>;
        type Replace11<X>;
    }

    // --- Implementations (1-12) ---

    impl<A> Tuple for (A,) {
        type Index0 = A;
        type Index1 = Never;
        type Index2 = Never;
        type Index3 = Never;
        type Index4 = Never;
        type Index5 = Never;
        type Index6 = Never;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X,);
        type Replace1<X> = Never;
        type Replace2<X> = Never;
        type Replace3<X> = Never;
        type Replace4<X> = Never;
        type Replace5<X> = Never;
        type Replace6<X> = Never;
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B> Tuple for (A, B) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = Never;
        type Index3 = Never;
        type Index4 = Never;
        type Index5 = Never;
        type Index6 = Never;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B);
        type Replace1<X> = (A, X);
        type Replace2<X> = Never;
        type Replace3<X> = Never;
        type Replace4<X> = Never;
        type Replace5<X> = Never;
        type Replace6<X> = Never;
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C> Tuple for (A, B, C) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = Never;
        type Index4 = Never;
        type Index5 = Never;
        type Index6 = Never;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C);
        type Replace1<X> = (A, X, C);
        type Replace2<X> = (A, B, X);
        type Replace3<X> = Never;
        type Replace4<X> = Never;
        type Replace5<X> = Never;
        type Replace6<X> = Never;
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D> Tuple for (A, B, C, D) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = Never;
        type Index5 = Never;
        type Index6 = Never;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D);
        type Replace1<X> = (A, X, C, D);
        type Replace2<X> = (A, B, X, D);
        type Replace3<X> = (A, B, C, X);
        type Replace4<X> = Never;
        type Replace5<X> = Never;
        type Replace6<X> = Never;
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E> Tuple for (A, B, C, D, E) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = Never;
        type Index6 = Never;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E);
        type Replace1<X> = (A, X, C, D, E);
        type Replace2<X> = (A, B, X, D, E);
        type Replace3<X> = (A, B, C, X, E);
        type Replace4<X> = (A, B, C, D, X);
        type Replace5<X> = Never;
        type Replace6<X> = Never;
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F> Tuple for (A, B, C, D, E, F) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = Never;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E, F);
        type Replace1<X> = (A, X, C, D, E, F);
        type Replace2<X> = (A, B, X, D, E, F);
        type Replace3<X> = (A, B, C, X, E, F);
        type Replace4<X> = (A, B, C, D, X, F);
        type Replace5<X> = (A, B, C, D, E, X);
        type Replace6<X> = Never;
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F, G> Tuple for (A, B, C, D, E, F, G) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = G;
        type Index7 = Never;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E, F, G);
        type Replace1<X> = (A, X, C, D, E, F, G);
        type Replace2<X> = (A, B, X, D, E, F, G);
        type Replace3<X> = (A, B, C, X, E, F, G);
        type Replace4<X> = (A, B, C, D, X, F, G);
        type Replace5<X> = (A, B, C, D, E, X, G);
        type Replace6<X> = (A, B, C, D, E, F, X);
        type Replace7<X> = Never;
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F, G, H> Tuple for (A, B, C, D, E, F, G, H) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = G;
        type Index7 = H;
        type Index8 = Never;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E, F, G, H);
        type Replace1<X> = (A, X, C, D, E, F, G, H);
        type Replace2<X> = (A, B, X, D, E, F, G, H);
        type Replace3<X> = (A, B, C, X, E, F, G, H);
        type Replace4<X> = (A, B, C, D, X, F, G, H);
        type Replace5<X> = (A, B, C, D, E, X, G, H);
        type Replace6<X> = (A, B, C, D, E, F, X, H);
        type Replace7<X> = (A, B, C, D, E, F, G, X);
        type Replace8<X> = Never;
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F, G, H, I> Tuple for (A, B, C, D, E, F, G, H, I) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = G;
        type Index7 = H;
        type Index8 = I;
        type Index9 = Never;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E, F, G, H, I);
        type Replace1<X> = (A, X, C, D, E, F, G, H, I);
        type Replace2<X> = (A, B, X, D, E, F, G, H, I);
        type Replace3<X> = (A, B, C, X, E, F, G, H, I);
        type Replace4<X> = (A, B, C, D, X, F, G, H, I);
        type Replace5<X> = (A, B, C, D, E, X, G, H, I);
        type Replace6<X> = (A, B, C, D, E, F, X, H, I);
        type Replace7<X> = (A, B, C, D, E, F, G, X, I);
        type Replace8<X> = (A, B, C, D, E, F, G, H, X);
        type Replace9<X> = Never;
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F, G, H, I, J> Tuple for (A, B, C, D, E, F, G, H, I, J) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = G;
        type Index7 = H;
        type Index8 = I;
        type Index9 = J;
        type Index10 = Never;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E, F, G, H, I, J);
        type Replace1<X> = (A, X, C, D, E, F, G, H, I, J);
        type Replace2<X> = (A, B, X, D, E, F, G, H, I, J);
        type Replace3<X> = (A, B, C, X, E, F, G, H, I, J);
        type Replace4<X> = (A, B, C, D, X, F, G, H, I, J);
        type Replace5<X> = (A, B, C, D, E, X, G, H, I, J);
        type Replace6<X> = (A, B, C, D, E, F, X, H, I, J);
        type Replace7<X> = (A, B, C, D, E, F, G, X, I, J);
        type Replace8<X> = (A, B, C, D, E, F, G, H, X, J);
        type Replace9<X> = (A, B, C, D, E, F, G, H, I, X);
        type Replace10<X> = Never;
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F, G, H, I, J, K> Tuple for (A, B, C, D, E, F, G, H, I, J, K) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = G;
        type Index7 = H;
        type Index8 = I;
        type Index9 = J;
        type Index10 = K;
        type Index11 = Never;

        type Replace0<X> = (X, B, C, D, E, F, G, H, I, J, K);
        type Replace1<X> = (A, X, C, D, E, F, G, H, I, J, K);
        type Replace2<X> = (A, B, X, D, E, F, G, H, I, J, K);
        type Replace3<X> = (A, B, C, X, E, F, G, H, I, J, K);
        type Replace4<X> = (A, B, C, D, X, F, G, H, I, J, K);
        type Replace5<X> = (A, B, C, D, E, X, G, H, I, J, K);
        type Replace6<X> = (A, B, C, D, E, F, X, H, I, J, K);
        type Replace7<X> = (A, B, C, D, E, F, G, X, I, J, K);
        type Replace8<X> = (A, B, C, D, E, F, G, H, X, J, K);
        type Replace9<X> = (A, B, C, D, E, F, G, H, I, X, K);
        type Replace10<X> = (A, B, C, D, E, F, G, H, I, J, X);
        type Replace11<X> = Never;
    }

    impl<A, B, C, D, E, F, G, H, I, J, K, L> Tuple for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Index0 = A;
        type Index1 = B;
        type Index2 = C;
        type Index3 = D;
        type Index4 = E;
        type Index5 = F;
        type Index6 = G;
        type Index7 = H;
        type Index8 = I;
        type Index9 = J;
        type Index10 = K;
        type Index11 = L;

        type Replace0<X> = (X, B, C, D, E, F, G, H, I, J, K, L);
        type Replace1<X> = (A, X, C, D, E, F, G, H, I, J, K, L);
        type Replace2<X> = (A, B, X, D, E, F, G, H, I, J, K, L);
        type Replace3<X> = (A, B, C, X, E, F, G, H, I, J, K, L);
        type Replace4<X> = (A, B, C, D, X, F, G, H, I, J, K, L);
        type Replace5<X> = (A, B, C, D, E, X, G, H, I, J, K, L);
        type Replace6<X> = (A, B, C, D, E, F, X, H, I, J, K, L);
        type Replace7<X> = (A, B, C, D, E, F, G, X, I, J, K, L);
        type Replace8<X> = (A, B, C, D, E, F, G, H, X, J, K, L);
        type Replace9<X> = (A, B, C, D, E, F, G, H, I, X, K, L);
        type Replace10<X> = (A, B, C, D, E, F, G, H, I, J, X, L);
        type Replace11<X> = (A, B, C, D, E, F, G, H, I, J, K, X);
    }
}

mod has_field_tuple_impls {
    use super::*;

    macro_rules! impl_project {
        ($idx:tt) => {
            #[inline(always)]
            fn project(outer: NonNull<Self>) -> NonNull<Self::Type> {
                unsafe { NonNull::new_unchecked(addr_of_mut!((*outer.as_ptr()).$idx)) }
            }
        };
    }

    // --- Tuple 1 ---
    impl<A> HasField<0> for (A,) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }

    // --- Tuple 2 ---
    impl<A, B> HasField<0> for (A, B) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }

    impl<A, B> HasField<1> for (A, B) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }

    // --- Tuple 3 ---
    impl<A, B, C> HasField<0> for (A, B, C) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C> HasField<1> for (A, B, C) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C> HasField<2> for (A, B, C) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }

    // --- Tuple 4 ---
    impl<A, B, C, D> HasField<0> for (A, B, C, D) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D> HasField<1> for (A, B, C, D) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D> HasField<2> for (A, B, C, D) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D> HasField<3> for (A, B, C, D) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }

    // --- Tuple 5 ---
    impl<A, B, C, D, E> HasField<0> for (A, B, C, D, E) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E> HasField<1> for (A, B, C, D, E) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E> HasField<2> for (A, B, C, D, E) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E> HasField<3> for (A, B, C, D, E) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E> HasField<4> for (A, B, C, D, E) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }

    // --- Tuple 6 ---
    impl<A, B, C, D, E, F> HasField<0> for (A, B, C, D, E, F) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F> HasField<1> for (A, B, C, D, E, F) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F> HasField<2> for (A, B, C, D, E, F) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F> HasField<3> for (A, B, C, D, E, F) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F> HasField<4> for (A, B, C, D, E, F) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F> HasField<5> for (A, B, C, D, E, F) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }

    // --- Tuple 7 ---
    impl<A, B, C, D, E, F, G> HasField<0> for (A, B, C, D, E, F, G) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F, G> HasField<1> for (A, B, C, D, E, F, G) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F, G> HasField<2> for (A, B, C, D, E, F, G) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F, G> HasField<3> for (A, B, C, D, E, F, G) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F, G> HasField<4> for (A, B, C, D, E, F, G) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F, G> HasField<5> for (A, B, C, D, E, F, G) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }
    impl<A, B, C, D, E, F, G> HasField<6> for (A, B, C, D, E, F, G) {
        type Type = G;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index6;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace6<This>;

        impl_project!(6);
    }

    // --- Tuple 8 ---
    impl<A, B, C, D, E, F, G, H> HasField<0> for (A, B, C, D, E, F, G, H) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F, G, H> HasField<1> for (A, B, C, D, E, F, G, H) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F, G, H> HasField<2> for (A, B, C, D, E, F, G, H) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F, G, H> HasField<3> for (A, B, C, D, E, F, G, H) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F, G, H> HasField<4> for (A, B, C, D, E, F, G, H) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F, G, H> HasField<5> for (A, B, C, D, E, F, G, H) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }
    impl<A, B, C, D, E, F, G, H> HasField<6> for (A, B, C, D, E, F, G, H) {
        type Type = G;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index6;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace6<This>;

        impl_project!(6);
    }
    impl<A, B, C, D, E, F, G, H> HasField<7> for (A, B, C, D, E, F, G, H) {
        type Type = H;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index7;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace7<This>;

        impl_project!(7);
    }

    // --- Tuple 9 ---
    impl<A, B, C, D, E, F, G, H, I> HasField<0> for (A, B, C, D, E, F, G, H, I) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<1> for (A, B, C, D, E, F, G, H, I) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<2> for (A, B, C, D, E, F, G, H, I) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<3> for (A, B, C, D, E, F, G, H, I) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<4> for (A, B, C, D, E, F, G, H, I) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<5> for (A, B, C, D, E, F, G, H, I) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<6> for (A, B, C, D, E, F, G, H, I) {
        type Type = G;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index6;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace6<This>;

        impl_project!(6);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<7> for (A, B, C, D, E, F, G, H, I) {
        type Type = H;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index7;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace7<This>;

        impl_project!(7);
    }
    impl<A, B, C, D, E, F, G, H, I> HasField<8> for (A, B, C, D, E, F, G, H, I) {
        type Type = I;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index8;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace8<This>;

        impl_project!(8);
    }

    // --- Tuple 10 ---
    impl<A, B, C, D, E, F, G, H, I, J> HasField<0> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<1> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<2> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<3> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<4> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<5> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<6> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = G;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index6;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace6<This>;

        impl_project!(6);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<7> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = H;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index7;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace7<This>;

        impl_project!(7);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<8> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = I;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index8;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace8<This>;

        impl_project!(8);
    }
    impl<A, B, C, D, E, F, G, H, I, J> HasField<9> for (A, B, C, D, E, F, G, H, I, J) {
        type Type = J;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index9;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace9<This>;

        impl_project!(9);
    }

    // --- Tuple 11 ---
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<0> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<1> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<2> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<3> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<4> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<5> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<6> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = G;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index6;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace6<This>;

        impl_project!(6);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<7> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = H;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index7;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace7<This>;

        impl_project!(7);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<8> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = I;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index8;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace8<This>;

        impl_project!(8);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<9> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = J;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index9;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace9<This>;

        impl_project!(9);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K> HasField<10> for (A, B, C, D, E, F, G, H, I, J, K) {
        type Type = K;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index10;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace10<This>;

        impl_project!(10);
    }

    // --- Tuple 12 ---
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<0> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = A;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index0;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace0<This>;

        impl_project!(0);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<1> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = B;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index1;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace1<This>;

        impl_project!(1);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<2> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = C;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index2;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace2<This>;

        impl_project!(2);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<3> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = D;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index3;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace3<This>;

        impl_project!(3);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<4> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = E;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index4;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace4<This>;

        impl_project!(4);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<5> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = F;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index5;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace5<This>;

        impl_project!(5);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<6> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = G;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index6;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace6<This>;

        impl_project!(6);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<7> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = H;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index7;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace7<This>;

        impl_project!(7);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<8> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = I;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index8;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace8<This>;

        impl_project!(8);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<9> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = J;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index9;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace9<This>;

        impl_project!(9);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<10> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = K;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index10;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace10<This>;

        impl_project!(10);
    }
    impl<A, B, C, D, E, F, G, H, I, J, K, L> HasField<11> for (A, B, C, D, E, F, G, H, I, J, K, L) {
        type Type = L;
        type FieldInit<OuterInit: Tuple> = OuterInit::Index11;
        type Overwrite<OuterInit: Tuple, This> = OuterInit::Replace11<This>;

        impl_project!(11);
    }
}
