use alloc::boxed::Box;

use framebus_core::{
    SubscriberId,
    buffer::{
        IncBuf, OutBuf,
        reference::{RefBuf, RefMutBuf},
    },
};
use idmint::IdMint;

use crate::{
    BusError, SubscriberLookupData,
    core::Subscriber,
    cpu::MemoryPools,
    driver::Driver,
    sys::{MessagePool, SubscriberRange},
};

#[repr(transparent)]
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AllocatedId(SubscriberId);
impl core::fmt::Debug for AllocatedId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("AllocatedId").field(&self.0.as_u8()).finish()
    }
}

impl AllocatedId {
    #[must_use]
    pub const fn get(&self) -> SubscriberId {
        self.0
    }
}

#[derive(Debug)]
pub(crate) struct SubscriberData<S: Subscriber, const M: usize> {
    incoming: IncBuf<M>,
    outgoing: OutBuf<M>,
    sub: Option<S>,
}

impl<S: Subscriber, const M: usize> SubscriberData<S, M> {
    unsafe fn null() -> Self {
        //TODO: fix
        Self {
            incoming: IncBuf::default(),
            outgoing: OutBuf::default(),
            sub: None,
        }
    }

    /// Write
    pub const fn incoming_mut(&mut self) -> RefMutBuf<'_, M> {
        unsafe { self.incoming.as_mut_buf() }
    }

    /// Read
    pub const fn outgoing_mut(&mut self) -> RefMutBuf<'_, M> {
        unsafe { self.outgoing.as_mut_buf() }
    }

    pub const fn outgoing_ref(&self) -> RefBuf<'_, M> {
        self.outgoing.as_ref_buf()
    }

    #[cfg(target_feature = "sse4.1")]
    pub const unsafe fn incoming_raw_ptr(&mut self) -> framebus_core::buffer::reference::RawBuf {
        unsafe { self.incoming.as_raw_buf() }
    }
}

const fn is_valid_u8<const V: usize>() -> bool {
    // 0 < V <= 255
    // V % 2 == 0
    V.is_multiple_of(2) && V <= u8::MAX as usize && V != 0
}

const fn is_valid_subscriber_parameter<const MS: usize>() -> bool {
    // 0 < M <= 255
    MS <= u8::MAX as usize && MS != 0
}

const fn is_valid_message_parameter<const MM: usize>() -> bool {
    // 0 < M <= u16::MAX
    MM <= u16::MAX as usize && MM != 0
}

#[derive(Debug)]
pub struct MessageBus<const MM: usize, const MG: usize, const MS: usize, S = Box<dyn Subscriber>>
where
    S: Subscriber,
{
    pool: MessagePool<MM, MS>,
    subscribers: Box<[SubscriberData<S, MM>; MS]>,
    mint: IdMint<SubscriberId>,
    driver: Driver<S, MM, MG, MS>,
}

impl<const MM: usize, const MG: usize, const MS: usize, S> Default for MessageBus<MM, MG, MS, S>
where
    S: Subscriber,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const MM: usize, const MG: usize, const MS: usize, S> MessageBus<MM, MG, MS, S>
where
    S: Subscriber,
{
    /// Creates a new message bus with the specified configuration and driver.
    #[must_use]
    pub fn new() -> Self {
        const {
            assert!(is_valid_u8::<MG>());
            assert!(is_valid_subscriber_parameter::<MS>());
            assert!(is_valid_message_parameter::<MM>());
        };

        let array = core::array::from_fn(|_| unsafe { SubscriberData::null() });

        Self {
            pool: MessagePool::new(),
            subscribers: Box::new(array),
            mint: IdMint::default(), // SubscriberId cannot be zero
            driver: Driver::new(),
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn new_id(&mut self) -> Result<SubscriberId, BusError> {
        let Some(id) = self.mint.issue() else {
            return Err(BusError::PoolExhausted { max: MS as u8 });
        };

        if id.as_u8() >= MS as u8 {
            self.mint.recycle(id);
            return Err(BusError::PoolExhausted { max: MS as u8 });
        }

        Ok(id)
    }

    /// Reserves a [`SubscriberId`].
    /// You should pass this ID to [`Self::insert_subscriber`] and [`Self::insert_subscriber_with`],
    /// or deallocate it using [`Self::dealloc_id`].
    ///
    /// Note: [`AllocatedId`] does not return the underlying [`SubscriberId`] to the ID pool when dropped.
    ///
    /// # Errors
    ///
    /// This function will return an error if pool exhausted.
    ///
    /// #Examples
    ///
    /// ```
    /// # include!("../docs/doc.rs");
    /// fn main() {
    ///     let mut bus = MessageBus::<Sub>::new();
    ///
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///     let id0 = bus.add_subscriber(Sub::new).unwrap();
    ///     let id1 = bus.insert_subscriber(allocated_id, Sub::new);
    ///
    ///     assert_eq!(id0.as_u8(), 2);
    ///     assert_eq!(id1.as_u8(), 1);
    /// }
    /// ```
    pub fn alloc_id(&mut self) -> Result<AllocatedId, BusError> {
        Ok(AllocatedId(self.new_id()?))
    }

    /// Recycles a [`SubscriberId`] previously allocated by [`Self::alloc_id`].
    ///
    /// # Examples
    ///
    /// ```
    /// # include!("../docs/doc.rs");
    /// fn main() {
    ///     let mut bus = MessageBus::<Sub>::new();
    ///
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///
    ///     let id0 = bus.add_subscriber(Sub::new).unwrap();
    ///     let id1 = bus.add_subscriber(Sub::new).unwrap();
    ///
    ///     bus.dealloc_id(allocated_id);
    ///
    ///     let id2 = bus.add_subscriber(Sub::new).unwrap();
    ///
    ///     assert_eq!(id0.as_u8(), 2);
    ///     assert_eq!(id1.as_u8(), 3);
    ///     assert_eq!(id2.as_u8(), 1);
    /// }
    /// ```
    #[allow(clippy::needless_pass_by_value)]
    pub fn dealloc_id(&mut self, id: AllocatedId) {
        self.mint.recycle(id.0);
    }

    fn add_subscriber_unchecked(
        &mut self,
        id: SubscriberId,
        inc: IncBuf<MM>,
        out: OutBuf<MM>,
        sub: S,
    ) {
        let data = &mut self.subscribers[id.as_usize()];
        data.incoming = inc;
        data.outgoing = out;
        data.sub = Some(sub);

        //self.driver.on_subscribe(id);
    }

    /// Adds a new subscriber with an allocated id and specified buffers.
    ///
    /// # Examples
    /// ```
    /// # include!("../docs/doc.rs");
    /// fn main() {
    ///     let mut bus = MessageBus::<Sub>::new();
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///
    ///     let inc = IncBuf::new();
    ///     let out = OutBuf::default();
    ///     let id = bus.insert_subscriber_with(
    ///         inc.clone(),
    ///         out.clone(),
    ///         allocated_id,
    ///         Sub::new(inc, out)
    ///     );
    ///
    ///     assert_eq!(id.as_u8(), 1);
    /// }
    /// ```
    #[allow(clippy::needless_pass_by_value)]
    pub fn insert_subscriber_with<R: Into<S>>(
        &mut self,
        inc: IncBuf<MM>,
        out: OutBuf<MM>,
        id: AllocatedId,
        sub: R,
    ) -> SubscriberId {
        self.add_subscriber_unchecked(id.0, inc, out, sub.into());
        id.0
    }

    /// Adds a new subscriber with an allocated id
    ///
    /// # Examples
    /// ```
    /// # include!("../docs/doc.rs");
    /// fn main() {
    ///     let mut bus = MessageBus::<Sub>::new();
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///
    ///     let id = bus.insert_subscriber(allocated_id, Sub::new);
    ///
    ///     assert_eq!(id.as_u8(), 1);
    /// }
    /// ```
    #[allow(clippy::needless_pass_by_value)]
    pub fn insert_subscriber<R: Into<S>>(
        &mut self,
        id: AllocatedId,
        sub: impl FnOnce(IncBuf<MM>, OutBuf<MM>) -> R,
    ) -> SubscriberId {
        let inc = IncBuf::default();
        let out = OutBuf::default();

        let sub = sub(inc.clone(), out.clone()).into();

        self.add_subscriber_unchecked(id.0, inc, out, sub);
        id.0
    }

    /// Adds a new subscriber with specified buffers
    ///
    /// # Errors
    /// Returns an error if the pool is exhausted.
    pub fn add_subscriber_with<R: Into<S>>(
        &mut self,
        inc: IncBuf<MM>,
        out: OutBuf<MM>,
        sub: R,
    ) -> Result<SubscriberId, BusError> {
        let id = self.new_id()?;
        self.add_subscriber_unchecked(id, inc, out, sub.into());
        Ok(id)
    }

    /// Adds a new subscriber
    ///
    /// # Errors
    /// Returns an error if the pool is exhausted.
    pub fn add_subscriber<R: Into<S>>(
        &mut self,
        sub: impl FnOnce(IncBuf<MM>, OutBuf<MM>) -> R,
    ) -> Result<SubscriberId, BusError> {
        let id = self.new_id()?;

        let inc = IncBuf::default();
        let out = OutBuf::default();

        let sub = sub(inc.clone(), out.clone()).into();

        self.add_subscriber_unchecked(id, inc, out, sub);

        Ok(id)
    }

    /// # Errors
    ///
    /// This function will return an error if the subscriber is not registered
    pub fn remove_subscriber(&mut self, id: SubscriberId) -> Result<S, BusError> {
        let Some(data) = self.subscribers.get_mut(id.as_usize()) else {
            return Err(BusError::InvalidSubscriberId);
        };

        let Some(sub) = data.sub.take() else {
            return Err(BusError::SubscriberNotRegistered);
        };

        self.driver.reset_permissions(id);
        self.mint.recycle(id);

        Ok(sub)
    }

    #[must_use]
    pub fn get_subscriber(&self, id: SubscriberId) -> Option<&S> {
        self.subscribers
            .get(id.as_usize())
            .and_then(|data| data.sub.as_ref())
    }

    pub fn get_subscriber_mut(&mut self, id: SubscriberId) -> Option<&mut S> {
        self.subscribers
            .get_mut(id.as_usize())
            .and_then(|data| data.sub.as_mut())
    }

    pub fn set_permission(&mut self, permission: SubscriberLookupData) {
        self.driver.set_permission(permission);
    }

    pub fn set_permissions<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = SubscriberLookupData>,
    {
        self.driver.set_permissions(iter);
    }

    pub fn reset_permissions(&mut self, id: SubscriberId) {
        self.driver.reset_permissions(id);
    }

    const ONE: SubscriberId = SubscriberId::new_u8(1).unwrap();

    fn last(&self) -> SubscriberId {
        self.mint.last().unwrap_or(Self::ONE)
    }

    fn subscriber_range(&self) -> SubscriberRange {
        //TODO: get first
        SubscriberRange::new(
            Self::ONE,
            self.mint.last().map_or_default(SubscriberId::as_u8),
        )
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "bus::tick", level = "trace")
    )]
    pub fn tick(&mut self) {
        let range = self.subscriber_range();
        let memory = MemoryPools {
            subscribers: &mut self.subscribers,
            message: &mut self.pool,
        };

        self.driver.process_messages(memory, range);

        let last = self.last().as_usize();
        self.subscribers[1..=last]
            .iter_mut()
            .flat_map(|d| &mut d.sub)
            .for_each(|sub| {
                cfg_select! {
                    feature = "tracing" => {
                        let span = tracing::span!(tracing::Level::INFO, "subscriber::notify()");
                        let _enter = span.enter();
                    }
                    _ => {}
                }
                sub.notify();
            });
    }

    pub fn full_tick(&mut self) {
        self.tick();
        self.tick();
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl<const MM: usize, const MG: usize, const MS: usize, S> MessageBus<MM, MG, MS, S>
where
    S: Subscriber,
{
    pub fn subscriber_list(&self) -> impl Iterator<Item = &S> {
        let last = self.last().as_usize();
        self.subscribers[1..=last].iter().flat_map(|d| &d.sub)
    }

    #[must_use]
    pub fn subscribers(&self) -> u8 {
        self.mint.used() - 1
    }
}
