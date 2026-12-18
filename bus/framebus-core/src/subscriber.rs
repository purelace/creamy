use alloc::boxed::Box;
use core::{any::Any, num::NonZeroU8};

use downcast_rs::{Downcast, impl_downcast};
use idmint::{
    Coin,
    impls::{NonZeroU8Mint, U8Mint},
};

#[repr(transparent)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubscriberId(NonZeroU8);

#[cfg_attr(coverage_nightly, coverage(off))]
impl SubscriberId {
    #[must_use]
    #[inline]
    pub const fn new(id: NonZeroU8) -> Self {
        Self(id)
    }

    #[must_use]
    #[inline]
    pub const fn new_u8(id: u8) -> Option<Self> {
        match NonZeroU8::new(id) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    #[must_use]
    #[inline]
    pub const unsafe fn new_unchecked(id: u8) -> Self {
        debug_assert!(id != 0);
        unsafe { Self(NonZeroU8::new_unchecked(id)) }
    }

    #[must_use]
    #[inline]
    pub const fn as_non_zero_u8(self) -> NonZeroU8 {
        self.0
    }

    #[must_use]
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self.0.get()
    }

    #[must_use]
    #[inline]
    pub const fn as_usize(self) -> usize {
        self.0.get() as usize
    }
}

impl Coin for SubscriberId {
    type Mint = NonZeroU8Mint;

    #[inline]
    fn new(value: <Self::Mint as idmint::Mint>::Value) -> Option<Self> {
        Some(Self(value))
    }

    #[inline]
    fn as_inner(&self) -> &<Self::Mint as idmint::Mint>::Value {
        &self.0
    }

    #[inline]
    fn to_inner(self) -> <Self::Mint as idmint::Mint>::Value {
        self.0
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl core::fmt::Display for SubscriberId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub trait Subscriber: Downcast + Any + 'static {
    fn notify(&mut self);
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl Subscriber for () {
    fn notify(&mut self) {}
}

impl<S: Subscriber + ?Sized> Subscriber for Box<S> {
    fn notify(&mut self) {
        (**self).notify();
    }
}

#[macro_export]
macro_rules! subscribers {
    ($name:ident,
        $(
            $variant:ident => $ty:ty,
        )*
    ) => {
        #[derive(Debug)]
        pub enum $name {
            $(
                $variant($ty),
            )*
        }

        impl Subscriber for $name {
            fn notify(&mut self) {
                match self {
                    $(
                        $name::$variant(value) => value.notify(),
                    )*
                }
            }
        }

        $(
            impl From<$ty> for $name {
                fn from(value: $ty) -> Self {
                    $name::$variant(value)
                }
            }
        )*
    };
}

#[macro_export]
macro_rules! impl_named_key {
    (@impl $src:ident::$variant:ident) => {
        fn wrap(value: Self::Value) -> $src {
            $src::$variant(value)
        }

        #[inline(always)]
        unsafe fn extract(input: $src) -> Self::Output {
            unsafe {
                let $src::$variant(value) = input else {
                    core::hint::unreachable_unchecked();
                };
                value
            }
        }

        #[inline(always)]
        unsafe fn extract_ref(input: &$src) -> &Self::Output {
            unsafe {
                let $src::$variant(value) = input else {
                    core::hint::unreachable_unchecked();
                };
                value
            }
        }

        #[inline(always)]
        unsafe fn extract_mut(input: &mut $src) -> &mut Self::Output {
            unsafe {
                let $src::$variant(value) = input else {
                    core::hint::unreachable_unchecked();
                };
                value
            }
        }
    };

    (Self for $target:ty => $src:ident::$variant:ident) => {
        impl $crate::KeyName<$src> for $target {
            type Output = $target;
            type Value = $target;

            impl_named_key!(@impl $src::$variant);
        }
    };

    ($key:ident $([ $( $gen:tt ),+ ])? for $target:ty => $src:ident::$variant:ident) => {
        pub struct $key;
        impl $crate::KeyName<$src> for $key {
            type Output = $target;
            type Value = $target;

            impl_named_key!(@impl $src::$variant);
        }
    };
}

impl_downcast!(Subscriber);
