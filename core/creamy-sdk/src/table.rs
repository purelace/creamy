use framebus_core::{ProtocolId, SubscriberId};

#[derive(Clone, Copy)]
struct Slice {
    offset: u8,
    length: u8,
}

impl Slice {
    const EMPTY: Self = Self {
        offset: 0,
        length: 0,
    };
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl core::fmt::Debug for Table {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let iter = self
            .slices
            .iter()
            .enumerate()
            .map(|(i, &Slice { offset, length })| {
                (
                    i,
                    &self.inner[offset as usize..offset as usize + length as usize],
                )
            });

        f.debug_map().entries(iter).finish()
    }
}

pub(crate) struct Table {
    inner: [Option<SubscriberId>; 256],
    slices: [Slice; 256],
    total: u8,
}

impl Table {
    pub const EMPTY: Self = Self {
        inner: [None; 256],
        slices: [Slice::EMPTY; 256],
        total: 0,
    };

    //TODO: represent destination and protocol as SubscriberId
    pub fn add(&mut self, protocol: u8, destination: u8) {
        assert_ne!(self.total, u8::MAX, "Table is full");

        let protocol = protocol as usize;

        if self.slices[protocol].length == 0 {
            self.slices[protocol].offset = self.total;
        }

        let start = self.slices[protocol].offset;
        let len = self.slices[protocol].length;
        let insertion_point = start + len;

        if insertion_point < self.total {
            let insertion_point = insertion_point as usize;
            let sender = insertion_point..self.total as usize;
            self.inner.copy_within(sender, insertion_point + 1);
        }

        self.inner[insertion_point as usize] = Some(SubscriberId::new_u8(destination).unwrap());

        for s in &mut self.slices {
            if s.length > 0 && s.offset >= insertion_point {
                s.offset += 1;
            }
        }

        self.slices[protocol].length += 1;
        self.total += 1;
    }

    pub fn remove(&mut self, protocol: u8, destination: u8) {
        let protocol = protocol as usize;
        let mut s = self.slices[protocol];
        if s.length == 0 {
            return;
        }

        let start = s.offset as usize;
        let len = s.length as usize;

        let slice = &mut self.inner[start..start + len];
        let mut remove_index = None;
        for (i, entry) in slice.iter().enumerate() {
            if let Some(id) = entry
                && id.as_u8() == destination
            {
                remove_index = Some(i);
                break;
            }
        }

        let Some(index_in_slice) = remove_index else {
            return;
        };
        let global_remove_index = start + index_in_slice;

        if global_remove_index < (self.total as usize) - 1 {
            let sender = (global_remove_index + 1)..(self.total as usize);
            self.inner.copy_within(sender, global_remove_index);
        }

        self.inner[(self.total as usize) - 1] = None;

        for other_slice in &mut self.slices {
            if other_slice.length > 0 && other_slice.offset > global_remove_index as u8 {
                other_slice.offset -= 1;
            }
        }

        s.length -= 1;
        self.total -= 1;

        if s.length == 0 {
            s.offset = 0;
        }

        self.slices[protocol] = s;
    }

    pub fn get(&self, protocol: ProtocolId) -> &[SubscriberId] {
        let Slice { offset, length } = self.slices[protocol.as_usize()];
        let offset = offset as usize;
        let length = length as usize;
        let slice = &self.inner[offset..offset + length];
        debug_assert!(slice.iter().all(Option::is_some));
        unsafe { core::slice::from_raw_parts(slice.as_ptr().cast(), slice.len()) }
    }
}

#[cfg(test)]
mod tests {
    use alloc::{vec, vec::Vec};
    use core::num::NonZeroU8;

    use framebus_core::{ProtocolId, SubscriberId};

    use super::Table;

    #[test]
    fn test_basic_add_and_remove() {
        let mut table = Table::EMPTY;

        table.add(10, 42);
        table.add(10, 43);
        table.add(5, 100);

        assert_eq!(table.slices[5].length, 1);
        assert_eq!(table.slices[10].length, 2);
        assert_eq!(table.total, 3);

        assert_eq!(table.slices[5].offset, 2);
        assert_eq!(table.slices[10].offset, 0);

        table.remove(10, 42);

        assert_eq!(table.slices[10].length, 1);
        assert_eq!(table.total, 2);

        let g10_start = table.slices[10].offset as usize;
        assert_eq!(table.inner[g10_start].unwrap().as_u8(), 43);

        assert_eq!(
            table.get(ProtocolId::new_u8(5).unwrap()),
            [SubscriberId::new(NonZeroU8::new(100).unwrap())]
        );
    }

    #[test]
    fn test_shift_and_order_preservation() {
        let mut table = Table::EMPTY;

        table.add(1, 11);
        table.add(2, 22);
        table.add(3, 33);

        table.add(1, 12);

        assert_eq!(table.slices[1].offset, 0);
        assert_eq!(table.slices[1].length, 2);

        assert_eq!(table.slices[2].offset, 2);
        assert_eq!(table.slices[3].offset, 3);

        let res: Vec<u8> = table.inner[0..4]
            .iter()
            .map(|o| o.unwrap().as_u8())
            .collect();
        assert_eq!(res, vec![11, 12, 22, 33]);
    }

    #[test]
    fn test_remove_last_element_in_protocol() {
        let mut table = Table::EMPTY;

        table.add(5, 55);
        table.add(6, 66);

        table.remove(5, 55);

        assert_eq!(table.slices[5].length, 0);
        assert_eq!(table.slices[6].offset, 0);
        assert_eq!(table.inner[0].unwrap().as_u8(), 66);
    }

    #[test]
    #[should_panic(expected = "Table is full")]
    fn test_table_overflow() {
        let mut table = Table::EMPTY;

        for i in 0..=255u8 {
            let destination = i % 250;
            let destination = destination + u8::from(destination == 0);

            table.add(0, destination);
        }

        table.add(0, 255);
    }

    #[test]
    fn test_remove_non_existent() {
        let mut table = Table::EMPTY;
        table.add(1, 10);

        table.remove(1, 99);
        table.remove(5, 10);

        assert_eq!(table.total, 1);
        assert_eq!(table.slices[1].offset, 0);
        assert_eq!(table.slices[1].length, 1);
    }
}
