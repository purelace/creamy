use core::marker::PhantomData;

use framebus_core::{KeyName, Subscriber, SubscriberId};

#[must_use]
pub struct Key<N> {
    id: SubscriberId,
    _phantom: PhantomData<N>,
}

impl<T> Key<T> {
    pub(crate) const fn new(id: SubscriberId) -> Self {
        Self {
            id,
            _phantom: PhantomData,
        }
    }

    #[must_use]
    pub const fn id(&self) -> SubscriberId {
        self.id
    }
}

pub struct Unnamed;
impl<S: Subscriber> KeyName<S> for Unnamed {
    type Output = S;
    type Value = S;

    fn wrap(value: Self::Value) -> S {
        value
    }

    unsafe fn extract(input: S) -> Self::Output {
        input
    }

    unsafe fn extract_ref(input: &S) -> &Self::Output {
        input
    }

    unsafe fn extract_mut(input: &mut S) -> &mut Self::Output {
        input
    }
}

impl Key<Unnamed> {
    pub(crate) const fn into_named<I: Subscriber, N: KeyName<I>>(self) -> Key<N> {
        Key::new(self.id)
    }
}
