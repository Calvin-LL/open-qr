use crate::generate::source::SourceInternal;

pub struct BitBuffer {
    buffer: Vec<u8>,
    sources: Vec<SourceInternal>,
    bit_len: u16,
}

pub struct FixedSizeBitBuffer {
    buffer: Vec<u8>,
    sources: Vec<SourceInternal>,
    bit_len: u16,
    max_bit_len: u16,
}

pub trait BitBufferLike {
    fn new_with_size(bit_len: u16) -> Self;
    fn bit_len(&self) -> u16;
    fn byte_len(&self) -> u16;
    fn buffer(&self) -> &[u8];
    fn sources(&self) -> &[SourceInternal];
    fn bit(&self, index: u16) -> bool {
        let buf_index = index / 8;
        let bit_index = index % 8;
        ((self.buffer()[buf_index as usize] >> (7 - bit_index)) & 1) != 0
    }
    fn source(&self, index: u16) -> SourceInternal {
        self.sources()[index as usize]
    }
    fn bit_source(&self, index: u16) -> (bool, SourceInternal) {
        (self.bit(index), self.source(index))
    }
    fn write_bits<T>(&mut self, value: T, length: u8, source: SourceInternal)
    where
        T: BitExtractable;
    fn write_bit(&mut self, bit: bool, source: SourceInternal);
    /// Require the current buffer length to be a multiple of 8
    fn write_byte_same_source(&mut self, byte: u8, source: SourceInternal) {
        self.write_byte(byte, &[source; 8]);
    }
    fn write_byte(&mut self, byte: u8, sources: &[SourceInternal]);

    fn iter(&self) -> impl Iterator<Item = (bool, SourceInternal)> {
        (0..self.bit_len()).map(|i| (self.bit(i), self.source(i).clone()))
    }
}

impl BitBuffer {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            sources: Vec::new(),
            bit_len: 0,
        }
    }
}

impl BitBufferLike for BitBuffer {
    fn new_with_size(bit_len: u16) -> Self {
        let byte_len = if bit_len % 8 == 0 {
            bit_len / 8
        } else {
            bit_len / 8 + 1
        };

        Self {
            buffer: Vec::with_capacity(byte_len as usize),
            sources: Vec::with_capacity(bit_len as usize),
            bit_len: bit_len,
        }
    }

    fn bit_len(&self) -> u16 {
        self.bit_len
    }

    fn byte_len(&self) -> u16 {
        self.buffer.len() as u16
    }

    // if length is larger than value's bit length, 0s will be written to the end
    // a length amount of bits will be written to the buffer
    fn write_bits<T>(&mut self, value: T, length: u8, source: SourceInternal)
    where
        T: BitExtractable,
    {
        for i in 0..length {
            let bit = value.bit_at((length - i) as usize - 1);
            self.write_bit(bit, source);
        }
    }

    fn write_bit(&mut self, bit: bool, source: SourceInternal) {
        let buf_index = (self.bit_len as usize) / 8;
        if self.buffer.len() <= buf_index {
            self.buffer.push(0);
        }

        let bit_index = self.bit_len % 8;
        if bit {
            self.buffer[buf_index] |= 0x80u8 >> bit_index;
        }

        self.bit_len += 1;
        self.sources.push(source);
    }

    fn write_byte(&mut self, byte: u8, sources: &[SourceInternal]) {
        assert!(self.bit_len % 8 == 0, "Bit length is not a multiple of 8");

        let buf_index = (self.bit_len as usize) / 8;
        if self.buffer.len() <= buf_index {
            self.buffer.push(byte);
        } else {
            self.buffer[buf_index] = byte;
        }

        self.sources.extend_from_slice(sources);
        self.bit_len += 8;
    }

    fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    fn sources(&self) -> &[SourceInternal] {
        &self.sources
    }
}

impl BitBufferLike for FixedSizeBitBuffer {
    fn new_with_size(bit_len: u16) -> Self {
        let byte_len = if bit_len % 8 == 0 {
            bit_len / 8
        } else {
            bit_len / 8 + 1
        };

        Self {
            buffer: vec![0; byte_len as usize],
            sources: Vec::with_capacity(byte_len as usize * 8),
            bit_len: 0,
            max_bit_len: bit_len,
        }
    }

    fn bit_len(&self) -> u16 {
        self.bit_len
    }

    fn byte_len(&self) -> u16 {
        self.buffer.len() as u16
    }

    // if length is larger than value's bit length, 0s will be written to the end
    // a length amount of bits will be written to the buffer
    fn write_bits<T>(&mut self, value: T, length: u8, source: SourceInternal)
    where
        T: BitExtractable,
    {
        let len = length as usize;
        assert!(
            self.bit_len as usize + len <= self.max_bit_len as usize,
            "Buffer is full"
        );
        if len == 0 {
            return;
        }
        let mut remaining = len;
        let bits = value.to_u64();
        let mut bit_pos = self.bit_len as usize;
        while remaining > 0 {
            let byte_idx = bit_pos >> 3;
            let bit_offset = bit_pos & 7;
            let avail = 8 - bit_offset;
            let take = remaining.min(avail);
            let chunk = ((bits >> (remaining - take)) & ((1u64 << take) - 1)) as u8;
            self.buffer[byte_idx] |= chunk << (avail - take);
            bit_pos += take;
            remaining -= take;
        }
        self.bit_len = bit_pos as u16;
        self.sources.resize(bit_pos, source);
    }

    fn write_bit(&mut self, bit: bool, source: SourceInternal) {
        assert!(self.bit_len < self.max_bit_len, "Buffer is full");

        let buf_index = self.bit_len / 8;
        let bit_index = self.bit_len % 8;
        if bit {
            self.buffer[buf_index as usize] |= 0x80u8 >> bit_index;
        }

        self.bit_len += 1;
        self.sources.push(source.clone());
    }

    fn write_byte(&mut self, byte: u8, sources: &[SourceInternal]) {
        assert!(self.bit_len < self.max_bit_len, "Buffer is full");
        assert!(self.bit_len % 8 == 0, "Bit length is not a multiple of 8");
        assert!(sources.len() == 8, "Sources length must be 8");

        let buf_index = (self.bit_len as usize) / 8;
        self.buffer[buf_index] = byte;
        self.sources.extend_from_slice(sources);
        self.bit_len += 8;
    }

    fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    fn sources(&self) -> &[SourceInternal] {
        &self.sources
    }
}

impl FixedSizeBitBuffer {
    pub fn max_bit_len(&self) -> u16 {
        self.max_bit_len
    }
}

pub trait BitExtractable {
    fn bit_at(&self, index: usize) -> bool;
    fn to_u64(&self) -> u64;
}

impl BitExtractable for u8 {
    #[inline]
    fn bit_at(&self, index: usize) -> bool {
        ((*self >> index) & 1) != 0
    }
    #[inline]
    fn to_u64(&self) -> u64 {
        *self as u64
    }
}

impl BitExtractable for u16 {
    #[inline]
    fn bit_at(&self, index: usize) -> bool {
        ((*self >> index) & 1) != 0
    }
    #[inline]
    fn to_u64(&self) -> u64 {
        *self as u64
    }
}

impl BitExtractable for u32 {
    #[inline]
    fn bit_at(&self, index: usize) -> bool {
        ((*self >> index) & 1) != 0
    }
    #[inline]
    fn to_u64(&self) -> u64 {
        *self as u64
    }
}

impl BitExtractable for u64 {
    #[inline]
    fn bit_at(&self, index: usize) -> bool {
        ((*self >> index) & 1) != 0
    }
    #[inline]
    fn to_u64(&self) -> u64 {
        *self
    }
}

impl BitExtractable for usize {
    #[inline]
    fn bit_at(&self, index: usize) -> bool {
        ((*self >> index) & 1) != 0
    }
    #[inline]
    fn to_u64(&self) -> u64 {
        *self as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_bits() {
        let test_data = 0b0100000101000010u16; // 'AB'
        let expected_data_bits = [
            false, true, false, false, false, false, false, true, false, true, false, false, false,
            false, true, false,
        ];

        let mut bit_buffer = BitBuffer::new();
        let mut fixed_size_bit_buffer = FixedSizeBitBuffer::new_with_size(16);

        assert_eq!(bit_buffer.bit_len(), 0);
        assert_eq!(fixed_size_bit_buffer.bit_len(), 0);

        bit_buffer.write_bits(test_data, 16, SourceInternal::Segment { index: 0 });
        fixed_size_bit_buffer.write_bits(test_data, 16, SourceInternal::Segment { index: 0 });
        assert_eq!(bit_buffer.bit_len(), 16);
        assert_eq!(fixed_size_bit_buffer.bit_len(), 16);

        for i in 0..expected_data_bits.len() {
            assert_eq!(
                bit_buffer.bit(i as u16),
                expected_data_bits[i],
                "Bit at index {i} should be {}",
                expected_data_bits[i]
            );
            assert_eq!(
                fixed_size_bit_buffer.bit(i as u16),
                expected_data_bits[i],
                "Bit at index {i} should be {}",
                expected_data_bits[i]
            );
            assert_eq!(
                bit_buffer.source(i as u16),
                SourceInternal::Segment { index: 0 },
                "Source at index {i} should be Segment {{ index: 0 }}",
            );
            assert_eq!(
                fixed_size_bit_buffer.source(i as u16),
                SourceInternal::Segment { index: 0 },
                "Source at index {i} should be Segment {{ index: 0 }}",
            );
        }

        assert_eq!(bit_buffer.buffer(), &[0b01000001u8, 0b01000010u8]);
        assert_eq!(
            fixed_size_bit_buffer.buffer(),
            &[0b01000001u8, 0b01000010u8]
        );

        assert_eq!(
            bit_buffer.sources(),
            &[SourceInternal::Segment { index: 0 }; 16]
        );
        assert_eq!(
            fixed_size_bit_buffer.sources(),
            &[SourceInternal::Segment { index: 0 }; 16]
        );
    }

    #[test]
    fn test_write_byte() {
        let test_data = &[0b01000001u8, 0b01000010u8]; // 'AB'
        let expected_data_bits = [
            false, true, false, false, false, false, false, true, false, true, false, false, false,
            false, true, false,
        ];

        let mut bit_buffer = BitBuffer::new();
        let mut fixed_size_bit_buffer = FixedSizeBitBuffer::new_with_size(16);

        assert_eq!(bit_buffer.bit_len(), 0);
        assert_eq!(fixed_size_bit_buffer.bit_len(), 0);

        bit_buffer.write_byte_same_source(test_data[0], SourceInternal::Segment { index: 0 });
        bit_buffer.write_byte_same_source(test_data[1], SourceInternal::Segment { index: 1 });

        fixed_size_bit_buffer
            .write_byte_same_source(test_data[0], SourceInternal::Segment { index: 0 });
        fixed_size_bit_buffer
            .write_byte_same_source(test_data[1], SourceInternal::Segment { index: 1 });

        assert_eq!(bit_buffer.bit_len(), 16);
        assert_eq!(fixed_size_bit_buffer.bit_len(), 16);

        for i in 0..expected_data_bits.len() {
            assert_eq!(
                bit_buffer.bit(i as u16),
                expected_data_bits[i],
                "Bit at index {i} should be {}",
                expected_data_bits[i]
            );
            assert_eq!(
                fixed_size_bit_buffer.bit(i as u16),
                expected_data_bits[i],
                "Bit at index {i} should be {}",
                expected_data_bits[i]
            );
            assert_eq!(
                bit_buffer.source(i as u16),
                SourceInternal::Segment {
                    index: if i < 8 { 0 } else { 1 }
                },
                "Source at index {i} should be Segment {{ index: if i < 8 {{ 0 }} else {{ 1 }} }}",
            );
            assert_eq!(
                fixed_size_bit_buffer.source(i as u16),
                SourceInternal::Segment {
                    index: if i < 8 { 0 } else { 1 }
                },
                "Source at index {i} should be Segment {{ index: if i < 8 {{ 0 }} else {{ 1 }} }}",
            );
        }

        assert_eq!(bit_buffer.buffer(), &[0b01000001u8, 0b01000010u8]);
        assert_eq!(
            fixed_size_bit_buffer.buffer(),
            &[0b01000001u8, 0b01000010u8]
        );

        assert_eq!(
            bit_buffer.sources(),
            &[
                [SourceInternal::Segment { index: 0 }; 8],
                [SourceInternal::Segment { index: 1 }; 8],
            ]
            .concat()
        );
        assert_eq!(
            fixed_size_bit_buffer.sources(),
            &[
                [SourceInternal::Segment { index: 0 }; 8],
                [SourceInternal::Segment { index: 1 }; 8],
            ]
            .concat()
        );
    }
}
