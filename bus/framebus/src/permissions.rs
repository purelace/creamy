#![allow(clippy::cast_possible_truncation)]

use alloc::{boxed::Box, vec};

use framebus_core::{ProtocolId, SubscriberId};
use idmint::IdMint;

use crate::BusError;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ProtocolDirection {
    /// Provider <-> Consumer
    Both,
    /// Provider --> Consumer
    ProviderToConsumer,
    /// Provider <-- Consumer
    ConsumerToProvider,
}

pub struct ProvidedProtocol {
    pub provider: SubscriberId,
    pub local_protocol: ProtocolId,
    pub direction: ProtocolDirection,
}

#[must_use]
pub struct AllocatedProtocolToken {
    global_id: ProtocolId,
}

impl AllocatedProtocolToken {
    #[must_use]
    pub const fn id(&self) -> ProtocolId {
        self.global_id
    }
}

#[must_use]
pub struct ProtocolToken {
    global_id: ProtocolId,
    local_id: ProtocolId,
    provider: SubscriberId,
    direction: ProtocolDirection,
}

impl ProtocolToken {
    #[must_use]
    pub const fn id(&self) -> ProtocolId {
        self.global_id
    }

    #[must_use]
    pub const fn local_id(&self) -> ProtocolId {
        self.local_id
    }

    #[must_use]
    pub const fn provider(&self) -> SubscriberId {
        self.provider
    }
}

pub struct ConsumeRequest {
    pub consumer: SubscriberId,
    pub local_protocol: ProtocolId,
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub struct PermissionToken {
    //global_protocol: ProtocolId,
    provider_protocol: ProtocolId,
    consumer_protocol: ProtocolId,
    provider: SubscriberId,
    consumer: SubscriberId,
    direction: ProtocolDirection,
    //generation: u32,
}

#[derive(Debug)]
pub struct PermissionTable<const MG: usize, const MS: usize> {
    send: Box<[u8]>,
    receive: Box<[u8]>,
    providers: Box<[u8; MG]>,
    mint: IdMint<ProtocolId>,
}

impl<const MG: usize, const MS: usize> PermissionTable<MG, MS> {
    pub(crate) fn new() -> Self {
        Self {
            send: vec![0u8; MG * MS].into(),
            receive: vec![0u8; MG * MS].into(),
            providers: Box::new([0; MG]),
            mint: IdMint::default(),
        }
    }

    /// Reserves a [`ProtocolId`].
    /// You should pass this ID to [`Self::insert_protocol`],
    /// or deallocate it using [`Self::dealloc_protocol`].
    ///
    /// # Node
    /// [`AllocatedProtocolToken`] does not return the underlying [`ProtocolId`] to the ID pool when dropped.
    ///
    /// # Errors
    /// This function will return an [`error`](BusError::ProtocolPoolExhausted) if the [`ProtocolId`] pool exhausted.
    pub fn alloc_protocol(&mut self) -> Result<AllocatedProtocolToken, BusError> {
        match self.mint.issue() {
            Some(global_id) => Ok(AllocatedProtocolToken { global_id }),
            None => Err(BusError::ProtocolPoolExhausted { max: MP as u8 }),
        }
    }

    pub fn insert_protocol(
        &mut self,
        protocol: ProvidedProtocol,
        token: AllocatedProtocolToken,
    ) -> ProtocolToken {
        self.providers[token.global_id.as_usize()] = protocol.provider.as_u8();
        ProtocolToken {
            global_id: token.global_id,
            local_id: protocol.local_protocol,
            provider: protocol.provider,
            direction: protocol.direction,
        }
    }

    pub fn dealloc_protocol(&mut self, token: AllocatedProtocolToken) {
        self.mint.recycle(token.global_id);
    }

    /// Adds a new global protocol and bind it to provider.
    ///
    /// # Note
    /// [`ProtocolToken`] does not unbind the global protocol from the provider when dropped.
    ///
    /// # Errors
    /// This function will return an [`error`](BusError::ProtocolPoolExhausted) if the [`ProtocolId`] pool exhausted.
    pub fn create_protocol(
        &mut self,
        protocol: ProvidedProtocol,
    ) -> Result<ProtocolToken, BusError> {
        match self.mint.issue() {
            Some(global_id) => {
                self.providers[global_id.as_usize()] = protocol.provider.as_u8();
                Ok(ProtocolToken {
                    global_id,
                    local_id: protocol.local_protocol,
                    provider: protocol.provider,
                    direction: protocol.direction,
                })
            }
            None => Err(BusError::ProtocolPoolExhausted { max: MP as u8 }),
        }
    }

    pub fn remove_protocol(&mut self, protocol: ProtocolToken) {
        self.mint.recycle(protocol.global_id);
        self.providers[protocol.global_id.as_usize()] = 0;
    }

    const fn set_send_permission(
        &mut self,
        sender: SubscriberId,
        sender_protocol: ProtocolId,
        global_protocol: ProtocolId,
    ) {
        let index = sender.as_usize() * MG + sender_protocol.as_usize();
        self.send[index] = global_protocol.as_u8();
    }

    const fn set_receive_permission(
        &mut self,
        receiver: SubscriberId,
        receiver_protocol: ProtocolId,
        global_protocol: ProtocolId,
    ) {
        let index = receiver.as_usize() * MG + global_protocol.as_usize();
        self.receive[index] = receiver_protocol.as_u8();
    }

    pub fn set_permission(
        &mut self,
        token: &ProtocolToken,
        consumer: ConsumeRequest,
    ) -> PermissionToken {
        if matches!(
            token.direction,
            ProtocolDirection::ProviderToConsumer | ProtocolDirection::Both
        ) {
            self.set_send_permission(token.provider, token.local_id, token.global_id);
            self.set_receive_permission(
                consumer.consumer,
                consumer.local_protocol,
                token.global_id,
            );
        }

        if matches!(
            token.direction,
            ProtocolDirection::ConsumerToProvider | ProtocolDirection::Both
        ) {
            self.set_send_permission(consumer.consumer, consumer.local_protocol, token.global_id);
            self.set_receive_permission(token.provider, token.local_id, token.global_id);
        }

        PermissionToken {
            //global_protocol: token.global_id,
            provider_protocol: token.local_id,
            consumer_protocol: consumer.local_protocol,
            provider: token.provider,
            consumer: consumer.consumer,
            direction: token.direction,
        }
    }

    // returns global protocol
    const fn unset_send_permission(
        &mut self,
        sender: SubscriberId,
        sender_protocol: ProtocolId,
    ) -> u8 {
        let index = sender.as_usize() * MG + sender_protocol.as_usize();
        core::mem::replace(&mut self.send[index], 0)
    }

    const fn unset_receive_permission(&mut self, receiver: SubscriberId, global_protocol: u8) {
        let index = receiver.as_usize() * MG + global_protocol as usize;
        self.receive[index] = 0;
    }

    pub fn unset_permission(&mut self, token: PermissionToken) {
        if matches!(
            token.direction,
            ProtocolDirection::ProviderToConsumer | ProtocolDirection::Both
        ) {
            let global_protocol =
                self.unset_send_permission(token.provider, token.provider_protocol);
            self.unset_receive_permission(token.consumer, global_protocol);
        }

        if matches!(
            token.direction,
            ProtocolDirection::ConsumerToProvider | ProtocolDirection::Both
        ) {
            let global_protocol =
                self.unset_send_permission(token.consumer, token.consumer_protocol);
            self.unset_receive_permission(token.provider, global_protocol);
        }
    }

    pub(crate) fn reset_permissions(&mut self, id: SubscriberId) {
        let id = id.as_usize();

        let start = id * MG;
        let end = start + MG;

        self.send[start..end].fill(0);
        self.receive[start..end].fill(0);
    }

    pub(crate) const fn send(&self) -> &[u8] {
        &self.send
    }

    pub(crate) const fn receive(&self) -> &[u8] {
        &self.receive
    }

    pub(crate) const fn provider(&self) -> &[u8; MG] {
        &self.providers
    }
}
