use alloc::{boxed::Box, vec};

use framebus_core::{ProtocolId, SubscriberId};

#[derive(Debug, Clone, Copy)]
pub struct SubscriberLookupData {
    pub global_protocol: ProtocolId,
    pub sender_protocol: ProtocolId,
    pub destination_protocol: ProtocolId,
    pub sender: SubscriberId,
    pub destination: SubscriberId,
}

impl SubscriberLookupData {
    const fn reverse(self) -> Self {
        Self {
            global_protocol: self.global_protocol,
            sender_protocol: self.destination_protocol,
            destination_protocol: self.sender_protocol,
            sender: self.destination,
            destination: self.sender,
        }
    }
}

#[derive(Debug)]
pub struct PermissionTalbe<const MG: usize, const MS: usize> {
    send: Box<[u8]>,
    receive: Box<[u8]>,
}

impl<const MG: usize, const MS: usize> PermissionTalbe<MG, MS> {
    pub fn new() -> Self {
        Self {
            send: vec![0u8; MG * MS].into(),
            receive: vec![0u8; MG * MS].into(),
        }
    }

    pub fn set_permission(&mut self, permission: SubscriberLookupData) {
        self.set_values(permission.reverse());
        self.set_values(permission);
    }

    pub fn set_permissions<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = SubscriberLookupData>,
    {
        iter.into_iter()
            .for_each(|permission| self.set_permission(permission));
    }

    const fn set_values(&mut self, data: SubscriberLookupData) {
        let sender_index = data.sender.as_usize() * MG + data.sender_protocol.as_usize();
        self.send[sender_index] = data.global_protocol.as_u8();

        let destination_index = data.destination.as_usize() * MG + data.global_protocol.as_usize();
        self.receive[destination_index] = data.destination_protocol.as_u8();
    }

    pub fn reset_permissions(&mut self, id: SubscriberId) {
        let id = id.as_usize();

        let start = id * MG;
        let end = start + MG;

        let slice = &mut self.send[start..end];
        slice.fill(0);

        let slice = &mut self.receive[start..end];
        slice.fill(0);
    }

    pub const fn send(&self) -> &[u8] {
        &self.send
    }

    pub const fn receive(&self) -> &[u8] {
        &self.receive
    }
}
