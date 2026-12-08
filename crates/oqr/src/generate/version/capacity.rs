use crate::generate::data_mode::{CharacterCountIndicatorBitLengthVersionRange, DataMode};
use crate::generate::error_correction::ErrorCorrectionLevel;
use crate::generate::version::Version;

impl Version {
    /// Returns how many bits can be stored with the specified QR code version
    /// and error correction level
    pub fn total_bit_capacity(&self) -> u16 {
        let total_codewords = self.codewords_count();

        total_codewords * 8
    }

    /// Returns how many data bits can be stored with the specified QR code version
    /// and error correction level
    pub fn data_bit_capacity(&self, error_correction_level: &ErrorCorrectionLevel) -> u16 {
        let total_codewords = self.codewords_count();
        let ec_total_codewords = error_correction_level.ec_codewords_count(&self);
        let data_total_codewords = total_codewords - ec_total_codewords;
        let data_total_codewords_bits = data_total_codewords * 8;

        data_total_codewords_bits
    }

    /// Returns how many data bits can be stored with the specified QR code version
    /// and error correction level if all the data is encoded in a single mode
    pub fn data_bit_capacity_with_mode(
        &self,
        error_correction_level: &ErrorCorrectionLevel,
        mode: &DataMode,
    ) -> u16 {
        let data_total_codewords_bits = self.data_bit_capacity(error_correction_level);

        let reserved_bits =
            mode.header_bit_len(&CharacterCountIndicatorBitLengthVersionRange::from(&self));
        let usable_bits = data_total_codewords_bits - reserved_bits as u16;

        usable_bits
    }

    /// Returns how many data chars can be stored with the specified QR code version
    /// and error correction level if all the data is encoded in a single mode
    pub fn data_char_capacity(
        &self,
        error_correction_level: &ErrorCorrectionLevel,
        mode: &DataMode,
    ) -> u16 {
        let usable_bits = self.data_bit_capacity_with_mode(error_correction_level, mode) as u32;

        match mode {
            DataMode::Numeric => ((usable_bits * 3) / 10) as u16,
            DataMode::Alphanumeric => ((usable_bits * 2) / 11) as u16,
            DataMode::Kanji | DataMode::Hanzi => (usable_bits / 13) as u16,
            DataMode::Byte => (usable_bits / 8) as u16,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Version;
    use crate::generate::error_correction::ErrorCorrectionLevel;

    /// Expected max bit capacity for versions 1-40, error correction levels [L, M, Q, H]
    const EXPECTED_BIT_CAPACITY: &[[u16; 4]] = &[
        [152, 128, 104, 72],
        [272, 224, 176, 128],
        [440, 352, 272, 208],
        [640, 512, 384, 288],
        [864, 688, 496, 368],
        [1088, 864, 608, 480],
        [1248, 992, 704, 528],
        [1552, 1232, 880, 688],
        [1856, 1456, 1056, 800],
        [2192, 1728, 1232, 976],
        [2592, 2032, 1440, 1120],
        [2960, 2320, 1648, 1264],
        [3424, 2672, 1952, 1440],
        [3688, 2920, 2088, 1576],
        [4184, 3320, 2360, 1784],
        [4712, 3624, 2600, 2024],
        [5176, 4056, 2936, 2264],
        [5768, 4504, 3176, 2504],
        [6360, 5016, 3560, 2728],
        [6888, 5352, 3880, 3080],
        [7456, 5712, 4096, 3248],
        [8048, 6256, 4544, 3536],
        [8752, 6880, 4912, 3712],
        [9392, 7312, 5312, 4112],
        [10208, 8000, 5744, 4304],
        [10960, 8496, 6032, 4768],
        [11744, 9024, 6464, 5024],
        [12248, 9544, 6968, 5288],
        [13048, 10136, 7288, 5608],
        [13880, 10984, 7880, 5960],
        [14744, 11640, 8264, 6344],
        [15640, 12328, 8920, 6760],
        [16568, 13048, 9368, 7208],
        [17528, 13800, 9848, 7688],
        [18448, 14496, 10288, 7888],
        [19472, 15312, 10832, 8432],
        [20528, 15936, 11408, 8768],
        [21616, 16816, 12016, 9136],
        [22496, 17728, 12656, 9776],
        [23648, 18672, 13328, 10208],
    ];

    #[test]
    fn test_bit_capacity() {
        for version_num in 1..=40 {
            let version = Version::try_from(version_num).unwrap();

            for (l, ec_level) in ErrorCorrectionLevel::iter().enumerate() {
                let bit_capacity = version.data_bit_capacity(&ec_level);
                assert_eq!(
                    bit_capacity,
                    EXPECTED_BIT_CAPACITY[version_num as usize - 1][l],
                    "Version {}, EC Level {:?}",
                    version_num,
                    ec_level
                );
            }
        }
    }

    /// Expected numeric capacity for versions 1-40, error correction levels [L, M, Q, H]
    const EXPECTED_NUMERIC_CAPACITY: &[[u16; 4]] = &[
        [41, 34, 27, 17],
        [77, 63, 48, 34],
        [127, 101, 77, 58],
        [187, 149, 111, 82],
        [255, 202, 144, 106],
        [322, 255, 178, 139],
        [370, 293, 207, 154],
        [461, 365, 259, 202],
        [552, 432, 312, 235],
        [652, 513, 364, 288],
        [772, 604, 427, 331],
        [883, 691, 489, 374],
        [1022, 796, 580, 427],
        [1101, 871, 621, 468],
        [1250, 991, 703, 530],
        [1408, 1082, 775, 602],
        [1548, 1212, 876, 674],
        [1725, 1346, 948, 746],
        [1903, 1500, 1063, 813],
        [2061, 1600, 1159, 919],
        [2232, 1708, 1224, 969],
        [2409, 1872, 1358, 1056],
        [2620, 2059, 1468, 1108],
        [2812, 2188, 1588, 1228],
        [3057, 2395, 1718, 1286],
        [3283, 2544, 1804, 1425],
        [3517, 2701, 1933, 1501],
        [3669, 2857, 2085, 1581],
        [3909, 3035, 2181, 1677],
        [4158, 3289, 2358, 1782],
        [4417, 3486, 2473, 1897],
        [4686, 3693, 2670, 2022],
        [4965, 3909, 2805, 2157],
        [5253, 4134, 2949, 2301],
        [5529, 4343, 3081, 2361],
        [5836, 4588, 3244, 2524],
        [6153, 4775, 3417, 2625],
        [6479, 5039, 3599, 2735],
        [6743, 5313, 3791, 2927],
        [7089, 5596, 3993, 3057],
    ];

    /// Expected alphanumeric capacity for versions 1-40, error correction levels [L, M, Q, H]
    const EXPECTED_ALPHANUMERIC_CAPACITY: &[[u16; 4]] = &[
        [25, 20, 16, 10],
        [47, 38, 29, 20],
        [77, 61, 47, 35],
        [114, 90, 67, 50],
        [154, 122, 87, 64],
        [195, 154, 108, 84],
        [224, 178, 125, 93],
        [279, 221, 157, 122],
        [335, 262, 189, 143],
        [395, 311, 221, 174],
        [468, 366, 259, 200],
        [535, 419, 296, 227],
        [619, 483, 352, 259],
        [667, 528, 376, 283],
        [758, 600, 426, 321],
        [854, 656, 470, 365],
        [938, 734, 531, 408],
        [1046, 816, 574, 452],
        [1153, 909, 644, 493],
        [1249, 970, 702, 557],
        [1352, 1035, 742, 587],
        [1460, 1134, 823, 640],
        [1588, 1248, 890, 672],
        [1704, 1326, 963, 744],
        [1853, 1451, 1041, 779],
        [1990, 1542, 1094, 864],
        [2132, 1637, 1172, 910],
        [2223, 1732, 1263, 958],
        [2369, 1839, 1322, 1016],
        [2520, 1994, 1429, 1080],
        [2677, 2113, 1499, 1150],
        [2840, 2238, 1618, 1226],
        [3009, 2369, 1700, 1307],
        [3183, 2506, 1787, 1394],
        [3351, 2632, 1867, 1431],
        [3537, 2780, 1966, 1530],
        [3729, 2894, 2071, 1591],
        [3927, 3054, 2181, 1658],
        [4087, 3220, 2298, 1774],
        [4296, 3391, 2420, 1852],
    ];

    /// Expected kanji capacity for versions 1-40, error correction levels [L, M, Q, H]
    const EXPECTED_KANJI_CAPACITY: &[[u16; 4]] = &[
        [10, 8, 7, 4],
        [20, 16, 12, 8],
        [32, 26, 20, 15],
        [48, 38, 28, 21],
        [65, 52, 37, 27],
        [82, 65, 45, 36],
        [95, 75, 53, 39],
        [118, 93, 66, 52],
        [141, 111, 80, 60],
        [167, 131, 93, 74],
        [198, 155, 109, 85],
        [226, 177, 125, 96],
        [262, 204, 149, 109],
        [282, 223, 159, 120],
        [320, 254, 180, 136],
        [361, 277, 198, 154],
        [397, 310, 224, 173],
        [442, 345, 243, 191],
        [488, 384, 272, 208],
        [528, 410, 297, 235],
        [572, 438, 314, 248],
        [618, 480, 348, 270],
        [672, 528, 376, 284],
        [721, 561, 407, 315],
        [784, 614, 440, 330],
        [842, 652, 462, 365],
        [902, 692, 496, 385],
        [940, 732, 534, 405],
        [1002, 778, 559, 430],
        [1066, 843, 604, 457],
        [1132, 894, 634, 486],
        [1201, 947, 684, 518],
        [1273, 1002, 719, 553],
        [1347, 1060, 756, 590],
        [1417, 1113, 790, 605],
        [1496, 1176, 832, 647],
        [1577, 1224, 876, 673],
        [1661, 1292, 923, 701],
        [1729, 1362, 972, 750],
        [1817, 1435, 1024, 784],
    ];

    /// Expected byte capacity for versions 1-40, error correction levels [L, M, Q, H]
    const EXPECTED_BYTE_CAPACITY: &[[u16; 4]] = &[
        [17, 14, 11, 7],
        [32, 26, 20, 14],
        [53, 42, 32, 24],
        [78, 62, 46, 34],
        [106, 84, 60, 44],
        [134, 106, 74, 58],
        [154, 122, 86, 64],
        [192, 152, 108, 84],
        [230, 180, 130, 98],
        [271, 213, 151, 119],
        [321, 251, 177, 137],
        [367, 287, 203, 155],
        [425, 331, 241, 177],
        [458, 362, 258, 194],
        [520, 412, 292, 220],
        [586, 450, 322, 250],
        [644, 504, 364, 280],
        [718, 560, 394, 310],
        [792, 624, 442, 338],
        [858, 666, 482, 382],
        [929, 711, 509, 403],
        [1003, 779, 565, 439],
        [1091, 857, 611, 461],
        [1171, 911, 661, 511],
        [1273, 997, 715, 535],
        [1367, 1059, 751, 593],
        [1465, 1125, 805, 625],
        [1528, 1190, 868, 658],
        [1628, 1264, 908, 698],
        [1732, 1370, 982, 742],
        [1840, 1452, 1030, 790],
        [1952, 1538, 1112, 842],
        [2068, 1628, 1168, 898],
        [2188, 1722, 1228, 958],
        [2303, 1809, 1283, 983],
        [2431, 1911, 1351, 1051],
        [2563, 1989, 1423, 1093],
        [2699, 2099, 1499, 1139],
        [2809, 2213, 1579, 1219],
        [2953, 2331, 1663, 1273],
    ];

    use crate::generate::data_mode::DataMode;
    use strum::IntoEnumIterator;

    #[test]
    fn test_char_capacity() {
        for version_num in 1..=40 {
            let version = Version::try_from(version_num).unwrap();

            for (l, ec_level) in ErrorCorrectionLevel::iter().enumerate() {
                // Test numeric capacity
                let numeric_capacity = version.data_char_capacity(&ec_level, &DataMode::Numeric);
                assert_eq!(
                    numeric_capacity,
                    EXPECTED_NUMERIC_CAPACITY[version_num as usize - 1][l],
                    "Version {}, EC Level {:?}, Numeric mode",
                    version_num,
                    ec_level
                );

                // Test alphanumeric capacity
                let alphanumeric_capacity =
                    version.data_char_capacity(&ec_level, &DataMode::Alphanumeric);
                assert_eq!(
                    alphanumeric_capacity,
                    EXPECTED_ALPHANUMERIC_CAPACITY[version_num as usize - 1][l],
                    "Version {}, EC Level {:?}, Alphanumeric mode",
                    version_num,
                    ec_level
                );

                // Test kanji capacity
                let kanji_capacity = version.data_char_capacity(&ec_level, &DataMode::Kanji);
                assert_eq!(
                    kanji_capacity,
                    EXPECTED_KANJI_CAPACITY[version_num as usize - 1][l],
                    "Version {}, EC Level {:?}, Kanji mode",
                    version_num,
                    ec_level
                );

                // Test byte capacity
                let byte_capacity = version.data_char_capacity(&ec_level, &DataMode::Byte);
                assert_eq!(
                    byte_capacity,
                    EXPECTED_BYTE_CAPACITY[version_num as usize - 1][l],
                    "Version {}, EC Level {:?}, Byte mode",
                    version_num,
                    ec_level
                );
            }
        }
    }
}
