/// Trait for types that support bit counting operations
pub trait BitCountable {
    fn is_zero(&self) -> bool;
    fn shift_right_one(self) -> Self;
}

impl BitCountable for u8 {
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0
    }

    #[inline]
    fn shift_right_one(self) -> Self {
        self >> 1
    }
}

impl BitCountable for u16 {
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0
    }

    #[inline]
    fn shift_right_one(self) -> Self {
        self >> 1
    }
}

impl BitCountable for u32 {
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0
    }

    #[inline]
    fn shift_right_one(self) -> Self {
        self >> 1
    }
}

impl BitCountable for u64 {
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0
    }

    #[inline]
    fn shift_right_one(self) -> Self {
        self >> 1
    }
}

impl BitCountable for usize {
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0
    }

    #[inline]
    fn shift_right_one(self) -> Self {
        self >> 1
    }
}

/// Count the number of bits after removing the most significant 0s
pub fn count_bits<T: BitCountable>(mut data: T) -> u8 {
    let mut count = 0;
    while !data.is_zero() {
        count += 1;
        data = data.shift_right_one();
    }
    count
}

/// Count the number of bits after removing the most significant 0s
pub const fn count_bits_u16(mut data: u16) -> u8 {
    let mut count = 0;
    while data != 0 {
        count += 1;
        data >>= 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_count_bits() {
        let test_data = vec![
            (0b00000000u8, 0u8),
            (0b00000001u8, 1u8),
            (0b00000010u8, 2u8),
            (0b00000100u8, 3u8),
            (0b00001000u8, 4u8),
        ];

        for (data, expected) in test_data {
            assert_eq!(
                count_bits(data),
                expected,
                "Should return correct BCH for value: {}",
                data
            );
        }
    }

    #[test]
    fn test_count_bits_u16() {
        let test_data = vec![
            (0b00000000u16, 0u8),
            (0b00000001u16, 1u8),
            (0b00000010u16, 2u8),
            (0b00000100u16, 3u8),
            (0b00001000u16, 4u8),
        ];

        for (data, expected) in test_data {
            assert_eq!(
                count_bits_u16(data),
                expected,
                "Should return correct BCH for value: {}",
                data
            );
        }
    }
}
