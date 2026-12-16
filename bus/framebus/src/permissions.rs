use alloc::{boxed::Box, vec};

use framebus_core::{ProtocolId, SubscriberId};
use idmint::IdMint;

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

pub struct AllocatedProtocolToken {
    global_id: ProtocolId,
}

impl AllocatedProtocolToken {
    #[must_use]
    pub const fn id(&self) -> ProtocolId {
        self.global_id
    }
}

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

pub struct ProtocolConsumer {
    pub consumer: SubscriberId,
    pub local_protocol: ProtocolId,
}

//#[derive(Debug, PartialEq, Eq)]
//pub struct PermissionToken {
//    global_protocol: ProtocolId,
//    sender_protocol: ProtocolId,
//    destination_protocol: ProtocolId,
//    sender: SubscriberId,
//    generation: u32,
//}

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

    pub fn alloc_protocol(&mut self) -> Option<AllocatedProtocolToken> {
        Some(AllocatedProtocolToken {
            global_id: self.mint.issue()?,
        })
    }

    #[allow(clippy::needless_pass_by_value)]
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

    #[allow(clippy::needless_pass_by_value)]
    pub fn dealloc_protocol(&mut self, token: AllocatedProtocolToken) {
        self.mint.recycle(token.global_id);
    }

    pub fn create_protocol(&mut self, protocol: ProvidedProtocol) -> Option<ProtocolToken> {
        let global_id = self.mint.issue()?;
        self.providers[global_id.as_usize()] = protocol.provider.as_u8();
        Some(ProtocolToken {
            global_id,
            local_id: protocol.local_protocol,
            provider: protocol.provider,
            direction: protocol.direction,
        })
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn remove_protocol(&mut self, protocol: ProtocolToken) {
        self.mint.recycle(protocol.global_id);
        self.providers[protocol.global_id.as_usize()] = 0;
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn create_permission(&mut self, token: &ProtocolToken, consumer: ProtocolConsumer) {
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

    pub(crate) fn reset_permissions(&mut self, id: SubscriberId) {
        let id = id.as_usize();

        let start = id * MG;
        let end = start + MG;

        let slice = &mut self.send[start..end];
        slice.fill(0);

        let slice = &mut self.receive[start..end];
        slice.fill(0);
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
