use alloc::{
    alloc::{dealloc, handle_alloc_error},
    boxed::Box,
    vec::Vec,
};
use core::{
    alloc::Layout,
    fmt::Debug,
    mem::{ManuallyDrop, MaybeUninit},
    ops::{Index, IndexMut, Range},
    ptr::{NonNull, drop_in_place},
};

use creamy_binary::{BinaryReader, BinaryWriter};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ArrayError {
    #[error(
        "array length ({actual} elements) exceeds maximum allowed u32::MAX ({} elements)",
        u32::MAX
    )]
    LengthOverflow {
        /// Count of items
        actual: usize,
    },

    #[error(
        "array size ({actual} bytes) exceeds maximum allowed u32::MAX ({} bytes)",
        u32::MAX
    )]
    ByteSizeOverflow {
        /// Sum of size of all elements (`size_of::`<T>() * len)
        actual: usize,
    },
}

#[repr(C, align(8))]
pub struct Array<T> {
    ptr: NonNull<T>,
    capacity: u32,
    #[cfg(target_pointer_width = "64")]
    _padding: [u8; 4],
    #[cfg(target_pointer_width = "32")]
    _padding: [u8; 8],
    #[cfg(target_pointer_width = "16")]
    _padding: compile_error!("16-bit targets are not supported"),
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl<T: Debug> Debug for Array<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T> Drop for Array<T> {
    fn drop(&mut self) {
        if self.ptr == NonNull::dangling() {
            return;
        }
        unsafe {
            for item in self.as_slice_mut() {
                drop_in_place(core::ptr::from_mut(item));
            }
            let layout = Layout::array::<T>(self.capacity as usize).expect("Unreachable!");
            dealloc(self.ptr.as_ptr().cast(), layout);
        }
    }
}

impl<T: Default + Clone> Array<T> {
    #[must_use]
    pub fn new(capacity: u32) -> Self {
        let mut uninit = Self::uninit(capacity);
        for slot in uninit.as_slice_mut() {
            slot.write(T::default());
        }
        unsafe { uninit.assume_init() }
    }
}

impl<T> Array<MaybeUninit<T>> {
    /// # Safety
    ///
    /// The caller must ensure that all elements are valid
    #[must_use]
    pub unsafe fn assume_init(self) -> Array<T> {
        let this = ManuallyDrop::new(self);
        Array {
            ptr: this.ptr.cast(),
            capacity: this.capacity,
            _padding: Default::default(),
        }
    }
}

impl<T> Array<T> {
    const _ZST_ASSERT: () = { assert!(size_of::<T>() != 0, "Zero sized types is not supported") };
    const _SIZE_ASSERT: () = { assert!(size_of::<Array<T>>() == 16, "bug: invalid array size") };
    const _ALIGN_ASSERT: () =
        { assert!(align_of::<Array<T>>() == 8, "bug: invalid array alignment") };

    fn new_uninit(capacity: u32) -> Self {
        if capacity == 0 {
            return Self {
                ptr: NonNull::dangling(),
                capacity,
                _padding: Default::default(),
            };
        }

        let layout = Layout::array::<T>(capacity as usize).expect("Allocation too large");
        let ptr = unsafe { alloc::alloc::alloc(layout).cast::<T>() };
        if let Some(ptr) = NonNull::new(ptr) {
            Self {
                ptr,
                capacity,
                _padding: Default::default(),
            }
        } else {
            handle_alloc_error(layout);
        }
    }

    #[must_use]
    pub fn uninit(capacity: u32) -> Array<MaybeUninit<T>> {
        Array::<MaybeUninit<T>>::new_uninit(capacity)
    }

    #[must_use]
    pub const fn as_slice(&self) -> &[T] {
        unsafe {
            core::slice::from_raw_parts(self.ptr.as_ptr().cast_const(), self.capacity as usize)
        }
    }

    pub const fn as_slice_mut(&mut self) -> &mut [T] {
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.capacity as usize) }
    }

    /// Returns `None` if size in bytes is more than `u32`
    #[must_use]
    pub fn size_in_bytes(&self) -> Option<u32> {
        (self.capacity as usize)
            .checked_mul(size_of::<T>())
            .and_then(|v| u32::try_from(v).ok())
    }

    #[must_use]
    pub const fn capacity(&self) -> u32 {
        self.capacity
    }

    #[must_use]
    pub fn into_boxed_slice(self) -> Box<[T]> {
        self.into_vec().into_boxed_slice()
    }

    #[must_use]
    #[allow(clippy::same_length_and_capacity)]
    pub fn into_vec(self) -> Vec<T> {
        let this = ManuallyDrop::new(self);
        let len = this.capacity as usize;
        unsafe { Vec::from_raw_parts(this.ptr.as_ptr(), len, len) }
    }

    fn into_maybe_uninit(self) -> Array<MaybeUninit<T>> {
        let this = ManuallyDrop::new(self);
        Array {
            ptr: this.ptr.cast(),
            capacity: this.capacity,
            _padding: Default::default(),
        }
    }

    #[cfg_attr(coverage_nightly, coverage(off))]
    pub fn iter(&self) -> core::slice::Iter<'_, T> {
        self.into_iter()
    }

    /// # Errors
    ///
    /// This function will return an error if:
    /// - `len > u32::MAX`
    /// - `size_of::<T>() * len > u32::MAX`
    #[cfg_attr(coverage_nightly, coverage(off))]
    pub fn try_from_iter<I: IntoIterator<Item = T>>(iter: I) -> Result<Self, ArrayError> {
        Self::try_from(iter.into_iter().collect::<Vec<_>>())
    }
}

impl<T> Index<u32> for Array<T> {
    type Output = T;

    fn index(&self, index: u32) -> &Self::Output {
        &self.as_slice()[index as usize]
    }
}

impl<T> IndexMut<u32> for Array<T> {
    fn index_mut(&mut self, index: u32) -> &mut Self::Output {
        &mut self.as_slice_mut()[index as usize]
    }
}

impl<T> Index<Range<u32>> for Array<T> {
    type Output = [T];

    fn index(&self, range: Range<u32>) -> &Self::Output {
        &self.as_slice()[range.start as usize..range.end as usize]
    }
}

impl<T> IndexMut<Range<u32>> for Array<T> {
    fn index_mut(&mut self, range: Range<u32>) -> &mut Self::Output {
        &mut self.as_slice_mut()[range.start as usize..range.end as usize]
    }
}

impl<T: BinaryWriter> BinaryWriter for Array<T> {
    fn write<
        W: creamy_binary::Write<Error: Send + Sync + 'static>,
        E: creamy_binary::Endianness,
    >(
        &self,
        writer: &mut W,
    ) -> Result<(), creamy_binary::WriteError<W::Error>> {
        self.capacity.write::<W, E>(writer)?;
        for item in self.as_slice() {
            item.write::<W, E>(writer)?;
        }

        Ok(())
    }
}

impl<T: BinaryReader> BinaryReader for Array<T> {
    fn read<R: creamy_binary::Read, E: creamy_binary::Endianness>(
        reader: &mut R,
    ) -> Result<Self, creamy_binary::ReadError<R::Error>> {
        let len = u32::read::<R, E>(reader)?;
        let mut array = Array::uninit(len);
        for index in 0..len {
            match T::read::<R, E>(reader) {
                Ok(value) => {
                    array[index] = MaybeUninit::new(value);
                }
                Err(err) => {
                    (0..index).for_each(|i| unsafe {
                        drop_in_place(core::ptr::from_mut(array[i].assume_init_mut()));
                    });
                    return Err(err);
                }
            }
        }
        unsafe { Ok(array.assume_init()) }
    }
}

fn validate_slice<T>(slice: &[T]) -> Result<u32, ArrayError> {
    let len = u32::try_from(slice.len()).map_err(|_| ArrayError::LengthOverflow {
        actual: slice.len(),
    })?;

    let bytes = slice
        .len()
        .checked_mul(size_of::<T>())
        .ok_or(ArrayError::ByteSizeOverflow { actual: usize::MAX })?;

    if u32::try_from(bytes).is_err() {
        return Err(ArrayError::ByteSizeOverflow { actual: bytes });
    }

    Ok(len)
}

impl<T: Clone> TryFrom<&[T]> for Array<T> {
    type Error = ArrayError;

    fn try_from(slice: &[T]) -> Result<Self, Self::Error> {
        let capacity = validate_slice(slice)?;
        let mut array = Array::new_uninit(capacity);
        (0..capacity).for_each(|i| array[i] = MaybeUninit::new(slice[i as usize].clone()));
        unsafe { Ok(array.assume_init()) }
    }
}

impl<T: Clone, const N: usize> TryFrom<&[T; N]> for Array<T> {
    type Error = ArrayError;

    fn try_from(slice: &[T; N]) -> Result<Self, Self::Error> {
        Self::try_from(slice.as_slice())
    }
}

impl<T> TryFrom<Box<[T]>> for Array<T> {
    type Error = ArrayError;

    fn try_from(value: Box<[T]>) -> Result<Self, Self::Error> {
        let capacity = validate_slice(&value)?;
        let mut value = ManuallyDrop::new(value);
        let ptr = value.as_mut_ptr();
        Ok(Self {
            ptr: unsafe { NonNull::new_unchecked(ptr) },
            capacity,
            _padding: Default::default(),
        })
    }
}

impl<T> From<Array<T>> for Box<[T]> {
    fn from(array: Array<T>) -> Self {
        array.into_boxed_slice()
    }
}

impl<T> TryFrom<Vec<T>> for Array<T> {
    type Error = ArrayError;

    fn try_from(value: Vec<T>) -> Result<Self, Self::Error> {
        let capacity = validate_slice(&value)?;
        let mut value = ManuallyDrop::new(value);
        let ptr = value.as_mut_ptr();
        Ok(Self {
            ptr: unsafe { NonNull::new_unchecked(ptr) },
            capacity,
            _padding: Default::default(),
        })
    }
}

impl<T> From<Array<T>> for Vec<T> {
    fn from(array: Array<T>) -> Self {
        array.into_vec()
    }
}

pub struct ArrayIter<T> {
    array: Array<MaybeUninit<T>>,
    index: u32,
}

impl<T> ArrayIter<T> {
    fn new(array: Array<T>) -> Self {
        Self {
            array: array.into_maybe_uninit(),
            index: 0,
        }
    }
}

impl<T> Iterator for ArrayIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.array.capacity() {
            return None;
        }
        let item = core::mem::replace(&mut self.array[self.index], MaybeUninit::uninit());
        self.index += 1;
        Some(unsafe { item.assume_init() })
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl<'a, T> IntoIterator for &'a Array<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<T> IntoIterator for Array<T> {
    type Item = T;
    type IntoIter = ArrayIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        ArrayIter::new(self)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, string::String, vec};

    use super::*;

    #[test]
    fn array_new() {
        let array: Array<u32> = Array::new(5);
        assert_eq!(array.capacity(), 5);
    }

    #[test]
    fn array_indexing() {
        let mut array: Array<u32> = Array::new(3);
        array[0] = 10;
        array[1] = 20;
        array[2] = 30;
        assert_eq!(array[0], 10);
        assert_eq!(array[1], 20);
        assert_eq!(array[2], 30);
    }

    #[test]
    fn array_size_in_bytes() {
        let array: Array<u32> = Array::new(5);
        assert_eq!(array.size_in_bytes(), Some(20));
    }

    #[test]
    fn array_binary_roundtrip() -> Result<(), Box<dyn core::error::Error>> {
        let mut original = Array::new(2);
        original[0] = 1u32;
        original[1] = 2u32;

        let mut writer = alloc::vec::Vec::new();
        original.write_ne(&mut writer).unwrap();
        let mut reader = &writer[..];
        let decoded = Array::<u32>::read_ne(&mut reader)?;
        assert_eq!(decoded[0], 1);
        assert_eq!(decoded[1], 2);
        Ok(())
    }

    #[test]
    fn array_uninit_and_assume_init() {
        let mut array = Array::<u32>::uninit(3);
        for i in 0..3 {
            array[i] = MaybeUninit::new(i + 1);
        }
        let array = unsafe { array.assume_init() };
        assert_eq!(array[0], 1);
        assert_eq!(array[1], 2);
        assert_eq!(array[2], 3);
    }

    #[test]
    fn array_memory_layout() {
        let array: Array<u32> = Array::new(5);
        assert!(array.ptr.is_aligned());
    }

    #[test]
    fn array_drop() {
        let mut array: Array<String> = Array::new(2);
        array[0] = String::from("Hello, World!");
        assert_eq!(array[0], "Hello, World!");
        assert_eq!(array[1], "");
        drop(array);
    }

    #[test]
    fn array_binary_invalid_value_leak_detection() -> Result<(), Box<dyn core::error::Error>> {
        let mut data = alloc::vec::Vec::new();
        2u32.write_ne(&mut data)?; // Count of elements

        alloc::string::String::from("hello").write_ne(&mut data)?;

        100u32.write_ne(&mut data)?; // Count of bytes in the string
        data.extend_from_slice(b"hi");

        let mut reader = &data[..];
        let result = Array::<alloc::string::String>::read_ne(&mut reader);
        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn array_from_slice() -> Result<(), Box<dyn core::error::Error>> {
        let slice = [1u32, 2, 3];
        let array: Array<u32> = Array::try_from(&slice)?;
        assert_eq!(array.as_slice(), &slice);
        Ok(())
    }

    #[test]
    fn array_from_vec() -> Result<(), Box<dyn core::error::Error>> {
        let vec = vec![4u32, 5, 6];
        let array: Array<u32> = Array::try_from(vec)?;
        assert_eq!(array.as_slice(), &[4, 5, 6]);
        Ok(())
    }

    #[test]
    fn array_from_box() -> Result<(), Box<dyn core::error::Error>> {
        let boxed = alloc::vec![7u32, 8, 9].into_boxed_slice();
        let array: Array<u32> = Array::try_from(boxed)?;
        assert_eq!(array.as_slice(), &[7, 8, 9]);
        Ok(())
    }

    #[test]
    fn array_into_vec() {
        let array: Array<u32> = Array::new(3);
        let vec: Vec<u32> = array.into();
        assert_eq!(vec.len(), 3);
    }

    #[test]
    fn array_into_box() {
        let array: Array<u32> = Array::new(3);
        let boxed: Box<[u32]> = array.into();
        assert_eq!(boxed.len(), 3);
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_validate_slice_length_overflow() {
        let slice = vec![0; u32::MAX as usize + 1];
        let result = Array::try_from(slice);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            ArrayError::LengthOverflow {
                actual: u32::MAX as usize + 1
            }
        );
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_validate_slice_size_overflow() {
        const COUNT: usize = u32::MAX as usize / size_of::<[u8; 1024]>() + 2;
        let mut large_slice = Vec::new();
        large_slice.resize(COUNT, [0u8; 1024]);
        let result = Array::try_from(large_slice);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            ArrayError::ByteSizeOverflow {
                actual: u32::MAX as usize + size_of::<[u8; 1024]>() + 1
            }
        );
    }

    #[test]
    fn array_iter_basic() {
        let array: Array<u32> = Array::new(3);
        let mut iter = array.into_iter();
        assert_eq!(iter.next(), Some(0));
        assert_eq!(iter.next(), Some(0));
        assert_eq!(iter.next(), Some(0));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn array_iter_multiple() {
        let mut array: Array<u32> = Array::new(3);
        array[0] = 10;
        array[1] = 20;
        array[2] = 30;

        let mut iter = array.into_iter();
        assert_eq!(iter.next(), Some(10));
        assert_eq!(iter.next(), Some(20));
        assert_eq!(iter.next(), Some(30));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn array_iter_empty() {
        let array: Array<u32> = Array::new(0);
        let mut iter = array.into_iter();
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn array_empty() {
        let array: Array<u32> = Array::new(0);
        drop(array);
    }

    #[test]
    fn array_index_range() {
        let mut array: Array<u32> = Array::new(5);
        array[0] = 10;
        array[1] = 20;
        array[2] = 30;
        array[3] = 40;
        array[4] = 50;

        // Test single element range
        assert_eq!(array[0..1], [10]);

        // Test multi-element range
        assert_eq!(array[1..3], [20, 30]);

        // Test full range
        assert_eq!(array[0..5], [10, 20, 30, 40, 50]);

        // Test empty range
        assert_eq!(array[2..2], []);
    }

    #[test]
    fn array_index_range_mut() {
        let mut array: Array<u32> = Array::new(5);
        array[0] = 10;
        array[1] = 20;
        array[2] = 30;
        array[3] = 40;
        array[4] = 50;

        // Modify a single element range
        let range = &mut array[0..1];
        range[0] = 100;
        assert_eq!(array[0], 100);

        // Modify a multi-element range
        let range = &mut array[1..3];
        range[0] = 200;
        range[1] = 300;
        assert_eq!(array[1], 200);
        assert_eq!(array[2], 300);

        // Modify the entire range
        let range = &mut array[0..5];
        range[0] = 1000;
        range[1] = 2000;
        range[2] = 3000;
        range[3] = 4000;
        range[4] = 5000;
        assert_eq!(array[0], 1000);
        assert_eq!(array[1], 2000);
        assert_eq!(array[2], 3000);
        assert_eq!(array[3], 4000);
        assert_eq!(array[4], 5000);
    }
}
