use alloc::boxed::Box;

use framebus_core::{
    KeyName, SubscriberId,
    buffer::{
        IncBuf, OutBuf,
        reference::{RefBuf, RefMutBuf},
    },
};
use idmint::IdMint;

use crate::{
    BusError,
    core::Subscriber,
    cpu::{MemoryPools, MessagePipeline, PipelineData},
    key::{Key, Unnamed},
    permissions::PermissionTable,
    sys::{FramePool, SubscriberRange},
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
pub struct FrameBus<const MM: usize, const MG: usize, const MS: usize, S = Box<dyn Subscriber>>
where
    S: Subscriber,
{
    pool: FramePool<MM, MS>,
    subscribers: Box<[SubscriberData<S, MM>; MS]>,
    mint: IdMint<SubscriberId>,
    permissions: PermissionTable<MG, MS>,
    pipeline: MessagePipeline<S, MM, MG, MS>,
}

impl<const MM: usize, const MG: usize, const MS: usize, S> Default for FrameBus<MM, MG, MS, S>
where
    S: Subscriber,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const MM: usize, const MG: usize, const MS: usize, S> FrameBus<MM, MG, MS, S>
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
            pool: FramePool::new(),
            subscribers: Box::new(array),
            mint: IdMint::default(), // SubscriberId cannot be zero
            permissions: PermissionTable::new(),
            pipeline: MessagePipeline::new(),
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
    ///     let mut bus = FrameBus::<Sub>::new();
    ///
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///     let key0 = bus.add_subscriber(Sub::new).unwrap();
    ///     let key1 = bus.insert_subscriber(allocated_id, Sub::new);
    ///
    ///     assert_eq!(key0.id().as_u8(), 2);
    ///     assert_eq!(key1.id().as_u8(), 1);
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
    ///     let mut bus = FrameBus::<Sub>::new();
    ///
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///
    ///     let key0 = bus.add_subscriber(Sub::new).unwrap();
    ///     let key1 = bus.add_subscriber(Sub::new).unwrap();
    ///
    ///     bus.dealloc_id(allocated_id);
    ///
    ///     let key2 = bus.add_subscriber(Sub::new).unwrap();
    ///
    ///     assert_eq!(key0.id().as_u8(), 2);
    ///     assert_eq!(key1.id().as_u8(), 3);
    ///     assert_eq!(key2.id().as_u8(), 1);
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
    }

    /// Adds a new subscriber with an allocated id and specified buffers.
    ///
    /// # Examples
    /// ```
    /// # include!("../docs/doc.rs");
    /// fn main() {
    ///     let mut bus = FrameBus::<Sub>::new();
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///
    ///     let inc = IncBuf::new();
    ///     let out = OutBuf::default();
    ///     let key = bus.insert_subscriber_with(
    ///         inc.clone(),
    ///         out.clone(),
    ///         allocated_id,
    ///         Sub::new(inc, out)
    ///     );
    ///
    ///     assert_eq!(key.id().as_u8(), 1);
    /// }
    /// ```
    pub fn insert_subscriber_with<R: Into<S>>(
        &mut self,
        inc: IncBuf<MM>,
        out: OutBuf<MM>,
        id: AllocatedId,
        sub: R,
    ) -> Key<Unnamed> {
        self.add_subscriber_unchecked(id.0, inc, out, sub.into());
        Key::new(id.0)
    }

    /// Adds a new subscriber with an allocated id
    ///
    /// # Examples
    /// ```
    /// # include!("../docs/doc.rs");
    /// fn main() {
    ///     let mut bus = FrameBus::<Sub>::new();
    ///     let allocated_id = bus.alloc_id().unwrap();
    ///
    ///     let key = bus.insert_subscriber(allocated_id, Sub::new);
    ///
    ///     assert_eq!(key.id().as_u8(), 1);
    /// }
    /// ```
    pub fn insert_subscriber<R: Into<S>>(
        &mut self,
        id: AllocatedId,
        sub: impl FnOnce(IncBuf<MM>, OutBuf<MM>) -> R,
    ) -> Key<Unnamed> {
        let inc = IncBuf::default();
        let out = OutBuf::default();
        let sub = sub(inc.clone(), out.clone()).into();
        self.add_subscriber_unchecked(id.0, inc, out, sub);
        Key::new(id.0)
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
    ) -> Result<Key<Unnamed>, BusError> {
        let id = self.new_id()?;
        self.add_subscriber_unchecked(id, inc, out, sub.into());
        Ok(Key::new(id))
    }

    /// Adds a new subscriber
    ///
    /// # Errors
    /// Returns an error if the pool is exhausted.
    pub fn add_subscriber<R: Into<S>>(
        &mut self,
        sub: impl FnOnce(IncBuf<MM>, OutBuf<MM>) -> R,
    ) -> Result<Key<Unnamed>, BusError> {
        let id = self.new_id()?;

        let inc = IncBuf::default();
        let out = OutBuf::default();
        let sub = sub(inc.clone(), out.clone()).into();
        self.add_subscriber_unchecked(id, inc, out, sub);

        Ok(Key::new(id))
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
        let mut data = PipelineData {
            permissions: &self.permissions,
            memory: MemoryPools {
                subscribers: &mut self.subscribers,
                frames: &mut self.pool,
            },
            subscriber_range: range,
        };

        self.pipeline.dispatch_messages(&mut data);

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

// Named
impl<const MM: usize, const MG: usize, const MS: usize, S> FrameBus<MM, MG, MS, S>
where
    S: Subscriber,
{
    pub fn insert_named_subscriber_with<N: KeyName<S>>(
        &mut self,
        inc: IncBuf<MM>,
        out: OutBuf<MM>,
        id: AllocatedId,
        sub: N::Value,
    ) -> Key<N> {
        self.insert_subscriber_with(inc, out, id, N::wrap(sub))
            .into_named()
    }

    pub fn insert_named_subscriber<N: KeyName<S>>(
        &mut self,
        id: AllocatedId,
        sub: impl FnOnce(IncBuf<MM>, OutBuf<MM>) -> N::Value,
    ) -> Key<N> {
        let inc = IncBuf::default();
        let out = OutBuf::default();
        let sub = N::wrap(sub(inc.clone(), out.clone()));
        self.add_subscriber_unchecked(id.0, inc, out, sub);
        Key::new(id.0)
    }

    /// Adds a new named subscriber with specified buffers
    ///
    /// # Errors
    /// Returns an error if the pool is exhausted.
    pub fn add_named_subscriber_with<N: KeyName<S>>(
        &mut self,
        inc: IncBuf<MM>,
        out: OutBuf<MM>,
        sub: N::Value,
    ) -> Result<Key<N>, BusError> {
        let key = self.add_subscriber_with(inc, out, N::wrap(sub))?;
        Ok(key.into_named())
    }

    /// Adds a new named subscriber
    ///
    /// # Errors
    /// Returns an error if the pool is exhausted.
    pub fn add_named_subscriber<N: KeyName<S>>(
        &mut self,
        sub: impl FnOnce(IncBuf<MM>, OutBuf<MM>) -> N::Value,
    ) -> Result<Key<N>, BusError> {
        let id = self.new_id()?;

        let inc = IncBuf::default();
        let out = OutBuf::default();
        let sub = N::wrap(sub(inc.clone(), out.clone()));
        self.add_subscriber_unchecked(id, inc, out, sub);

        Ok(Key::new(id))
    }

    /// # Errors
    ///
    /// This function will return an error if the subscriber is not registered
    pub fn remove_subscriber<N: KeyName<S>>(&mut self, key: Key<N>) -> Result<N::Output, BusError> {
        let id = key.id();

        unsafe {
            let data = self.subscribers.get_unchecked_mut(id.as_usize());
            let sub = data.sub.take().unwrap_unchecked();

            // TODO: fix
            data.incoming = IncBuf::default();
            data.outgoing = OutBuf::default();

            self.permissions.reset_permissions(id);
            self.mint.recycle(id);
            Ok(N::extract(sub))
        }
    }

    #[must_use]
    pub fn get_named_subscriber<N: KeyName<S>>(&self, key: &Key<N>) -> &N::Output {
        unsafe {
            let data = self.subscribers.get_unchecked(key.id().as_usize());
            debug_assert!(data.sub.is_some());
            let sub = data.sub.as_ref().unwrap_unchecked();
            N::extract_ref(sub)
        }
    }

    pub fn get_named_subscriber_mut<N: KeyName<S>>(&mut self, key: &Key<N>) -> &mut N::Output {
        unsafe {
            let data = self.subscribers.get_unchecked_mut(key.id().as_usize());
            debug_assert!(data.sub.is_some());
            let sub = data.sub.as_mut().unwrap_unchecked();
            N::extract_mut(sub)
        }
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl<const MM: usize, const MG: usize, const MS: usize, S> FrameBus<MM, MG, MS, S>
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

    pub const fn permissions(&mut self) -> &mut PermissionTable<MG, MS> {
        &mut self.permissions
    }
}
