use core::fmt::Debug;

use crate::{ProtocolId, SubscriberId};

pub trait TypedMessage: Debug + Copy + Clone {
    fn dst(&self) -> u8;
    fn with_dst(&mut self, dst: SubscriberId) -> &mut Self;
    fn src(&self) -> u8;
    fn protocol(&self) -> u8;
    fn with_protocol(&mut self, protocol: ProtocolId) -> &mut Self;
    fn kind(&self) -> u8;
    fn with_kind(&mut self, kind: u8) -> &mut Self;
}

#[macro_export]
macro_rules! impl_typed_message {
    (
        $target: ident {
            $($name:ident: $type:ty,)* $(,)?
        }
    ) => {
        #[derive(Debug, Clone, Copy)]
        #[repr(C, align(32))]
        pub struct $target {
            pub dst: $crate::SubscriberId,
            pub protocol: $crate::ProtocolId,
            pub src: $crate::SubscriberId,
            pub kind: u8,
            $(
                pub $name: $type,
            )*
        }

        impl $crate::message::TypedMessage for $target {
            fn dst(&self) -> u8 {
                self.dst.as_u8()
            }

            fn with_dst(&mut self, value: $crate::SubscriberId) -> &mut Self {
                self.dst = value;
                self
            }

            fn src(&self) -> u8 {
                self.src.as_u8()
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
pub const fn cast_message<T: TypedMessage, F: TypedMessage>(message: F) -> T {
    *cast_message_ref(&message)
}

#[inline]
pub const fn cast_message_ref<T: TypedMessage, F: TypedMessage>(message: &F) -> &T {
    const {
        assert!(size_of::<F>() == size_of::<T>());
        assert!(align_of::<F>() == align_of::<T>());
    }
    unsafe { &*core::ptr::from_ref(message).cast::<T>() }
}
