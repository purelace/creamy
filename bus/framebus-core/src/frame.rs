use core::fmt::Debug;

use crate::{ProtocolId, SubscriberId, UntypedFrame};

pub unsafe trait Zeroed {}
pub unsafe trait InitPads {
    type Output: Zeroed;
    fn init(&self) -> Self::Output;
}

macro_rules! impl_init_pads {
    ($target:path) => {
        unsafe impl Zeroed for $target {}
        unsafe impl InitPads for $target {
            type Output = Self;
            #[inline(always)]
            fn init(&self) -> Self::Output {
                *self
            }
        }
    };
}

impl_init_pads!(u8);
impl_init_pads!(u16);
impl_init_pads!(u32);
impl_init_pads!(u64);
impl_init_pads!(u128);

impl_init_pads!(i8);
impl_init_pads!(i16);
impl_init_pads!(i32);
impl_init_pads!(i64);
impl_init_pads!(i128);

impl_init_pads!(f32);
impl_init_pads!(f64);

impl_init_pads!(bool);

unsafe impl<const N: usize> Zeroed for [u8; N] {}
unsafe impl<const N: usize> InitPads for [u8; N] {
    type Output = Self;
    #[inline]
    fn init(&self) -> Self::Output {
        *self
    }
}

pub unsafe trait Frame: Debug + Copy + Clone + InitPads<Output = UntypedFrame> {
    fn destination(&self) -> u8;
    fn with_destination(&mut self, destination: SubscriberId) -> &mut Self;
    fn sender(&self) -> u8;
    fn protocol(&self) -> u8;
    fn with_protocol(&mut self, protocol: ProtocolId) -> &mut Self;
    fn kind(&self) -> u8;
    fn with_kind(&mut self, kind: u8) -> &mut Self;
}

#[macro_export]
macro_rules! impl_typed_frame {
    (
        $target: ident {
            $($name:ident: $type:ty),* $(,)?
        }
    ) => {
        #[derive(Debug, Clone, Copy)]
        #[repr(C, align(32))]
        pub struct $target {
            pub destination: $crate::SubscriberId,
            pub protocol: $crate::ProtocolId,
            pub sender: $crate::SubscriberId,
            pub kind: u8,
            $(
                pub $name: $type,
            )*
        }

        impl $target {
            #[doc(hidden)]
            const _ASSERT_SIZE: () = {
                assert!(size_of::<$target>() == 32);
            };

            #[doc(hidden)]
            fn __assert_impl<T: $crate::frame::InitPads>() {}
            const _ASSERT: () = {
                $(
                    let _ = Self::__assert_impl::<$type>;
                )*
            };
        }

        unsafe impl $crate::frame::InitPads for $target {
            type Output = $crate::UntypedFrame;
            #[inline(always)]
            fn init(&self) -> Self::Output {
                let mut buf = [0u8; 32];

                unsafe {
                    let sender_ptr = core::ptr::from_ref(self).cast::<u8>();
                    let destination_ptr = buf.as_mut_ptr();

                    macro_rules! copy_field {
                        ($field:ident) => {
                            let offset = core::mem::offset_of!(Self, $field);
                            let size = core::mem::size_of_val(&self.$field);
                            core::ptr::copy_nonoverlapping(
                                sender_ptr.add(offset),
                                destination_ptr.add(offset),
                                size,
                            );
                        };
                    }

                    copy_field!(destination);
                    copy_field!(protocol);
                    copy_field!(sender);
                    copy_field!(kind);
                    $(
                        copy_field!($name);
                    )*

                    core::mem::transmute::<[u8; 32], $crate::UntypedFrame>(buf)
                }
            }
        }

        unsafe impl $crate::frame::Frame for $target {
            fn destination(&self) -> u8 {
                self.destination.as_u8()
            }

            fn with_destination(&mut self, value: $crate::SubscriberId) -> &mut Self {
                self.destination = value;
                self
            }

            fn sender(&self) -> u8 {
                self.sender.as_u8()
            }

            fn protocol(&self) -> u8 {
                self.protocol.as_u8()
            }

            fn with_protocol(&mut self, value: $crate::ProtocolId) -> &mut Self {
                self.protocol = value;
                self
            }

            fn kind(&self) -> u8 {
                self.kind
            }

            fn with_kind(&mut self, value: u8) -> &mut Self {
                self.kind = value;
                self
            }
        }
    };
}

#[inline]
pub const fn cast_frame<T: Frame, F: Frame>(frame: F) -> T {
    *cast_frame_ref(&frame)
}

#[inline]
pub const fn cast_frame_ref<T: Frame, F: Frame>(frame: &F) -> &T {
    const {
        assert!(size_of::<F>() == size_of::<T>());
        assert!(align_of::<F>() == align_of::<T>());
    }
    unsafe { &*core::ptr::from_ref(frame).cast::<T>() }
}
