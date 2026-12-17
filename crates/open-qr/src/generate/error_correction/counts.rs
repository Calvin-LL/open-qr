use crate::{generate::version::Version, symbol::ErrorCorrectionLevel};

const EC_BLOCKS_TABLE: &[[u8; 4]] = &[
    // L  M  Q  H
    [1, 1, 1, 1],     // Version 1
    [1, 1, 1, 1],     // Version 2
    [1, 1, 2, 2],     // Version 3
    [1, 2, 2, 4],     // Version 4
    [1, 2, 4, 4],     // Version 5
    [2, 4, 4, 4],     // Version 6
    [2, 4, 6, 5],     // Version 7
    [2, 4, 6, 6],     // Version 8
    [2, 5, 8, 8],     // Version 9
    [4, 5, 8, 8],     // Version 10
    [4, 5, 8, 11],    // Version 11
    [4, 8, 10, 11],   // Version 12
    [4, 9, 12, 16],   // Version 13
    [4, 9, 16, 16],   // Version 14
    [6, 10, 12, 18],  // Version 15
    [6, 10, 17, 16],  // Version 16
    [6, 11, 16, 19],  // Version 17
    [6, 13, 18, 21],  // Version 18
    [7, 14, 21, 25],  // Version 19
    [8, 16, 20, 25],  // Version 20
    [8, 17, 23, 25],  // Version 21
    [9, 17, 23, 34],  // Version 22
    [9, 18, 25, 30],  // Version 23
    [10, 20, 27, 32], // Version 24
    [12, 21, 29, 35], // Version 25
    [12, 23, 34, 37], // Version 26
    [12, 25, 34, 40], // Version 27
    [13, 26, 35, 42], // Version 28
    [14, 28, 38, 45], // Version 29
    [15, 29, 40, 48], // Version 30
    [16, 31, 43, 51], // Version 31
    [17, 33, 45, 54], // Version 32
    [18, 35, 48, 57], // Version 33
    [19, 37, 51, 60], // Version 34
    [19, 38, 53, 63], // Version 35
    [20, 40, 56, 66], // Version 36
    [21, 43, 59, 70], // Version 37
    [22, 45, 62, 74], // Version 38
    [24, 47, 65, 77], // Version 39
    [25, 49, 68, 81], // Version 40
];

const EC_CODEWORDS_TABLE: &[[u16; 4]] = &[
    // L  M  Q  H
    [7, 10, 13, 17],         // Version 1
    [10, 16, 22, 28],        // Version 2
    [15, 26, 36, 44],        // Version 3
    [20, 36, 52, 64],        // Version 4
    [26, 48, 72, 88],        // Version 5
    [36, 64, 96, 112],       // Version 6
    [40, 72, 108, 130],      // Version 7
    [48, 88, 132, 156],      // Version 8
    [60, 110, 160, 192],     // Version 9
    [72, 130, 192, 224],     // Version 10
    [80, 150, 224, 264],     // Version 11
    [96, 176, 260, 308],     // Version 12
    [104, 198, 288, 352],    // Version 13
    [120, 216, 320, 384],    // Version 14
    [132, 240, 360, 432],    // Version 15
    [144, 280, 408, 480],    // Version 16
    [168, 308, 448, 532],    // Version 17
    [180, 338, 504, 588],    // Version 18
    [196, 364, 546, 650],    // Version 19
    [224, 416, 600, 700],    // Version 20
    [224, 442, 644, 750],    // Version 21
    [252, 476, 690, 816],    // Version 22
    [270, 504, 750, 900],    // Version 23
    [300, 560, 810, 960],    // Version 24
    [312, 588, 870, 1050],   // Version 25
    [336, 644, 952, 1110],   // Version 26
    [360, 700, 1020, 1200],  // Version 27
    [390, 728, 1050, 1260],  // Version 28
    [420, 784, 1140, 1350],  // Version 29
    [450, 812, 1200, 1440],  // Version 30
    [480, 868, 1290, 1530],  // Version 31
    [510, 924, 1350, 1620],  // Version 32
    [540, 980, 1440, 1710],  // Version 33
    [570, 1036, 1530, 1800], // Version 34
    [570, 1064, 1590, 1890], // Version 35
    [600, 1120, 1680, 1980], // Version 36
    [630, 1204, 1770, 2100], // Version 37
    [660, 1260, 1860, 2220], // Version 38
    [720, 1316, 1950, 2310], // Version 39
    [750, 1372, 2040, 2430], // Version 40
];

impl ErrorCorrectionLevel {
    /// Returns the number of error correction block that the QR Code should contain
    /// for the specified version and error correction level.
    pub fn ec_blocks_count(&self, version: &Version) -> u8 {
        match self {
            ErrorCorrectionLevel::Low => EC_BLOCKS_TABLE[((*version as u8) - 1) as usize][0],
            ErrorCorrectionLevel::Medium => EC_BLOCKS_TABLE[((*version as u8) - 1) as usize][1],
            ErrorCorrectionLevel::Quartile => EC_BLOCKS_TABLE[((*version as u8) - 1) as usize][2],
            ErrorCorrectionLevel::High => EC_BLOCKS_TABLE[((*version as u8) - 1) as usize][3],
        }
    }

    /// Returns the number of error correction codewords to use for the specified
    /// version and error correction level.
    pub fn ec_codewords_count(&self, version: &Version) -> u16 {
        match self {
            ErrorCorrectionLevel::Low => EC_CODEWORDS_TABLE[((*version as u8) - 1) as usize][0],
            ErrorCorrectionLevel::Medium => EC_CODEWORDS_TABLE[((*version as u8) - 1) as usize][1],
            ErrorCorrectionLevel::Quartile => {
                EC_CODEWORDS_TABLE[((*version as u8) - 1) as usize][2]
            }
            ErrorCorrectionLevel::High => EC_CODEWORDS_TABLE[((*version as u8) - 1) as usize][3],
        }
    }

    // see table in https://www.thonky.com/qr-code-tutorial/error-correction-table

    /// Returns the number of blocks in group 1
    pub fn blocks_in_group1(&self, version: &Version) -> u8 {
        let ec_total_blocks = self.ec_blocks_count(version);

        let blocks_in_group1 = ec_total_blocks - self.blocks_in_group2(&version);

        blocks_in_group1 as u8
    }
    /// Returns the number of blocks in group 2
    pub fn blocks_in_group2(&self, version: &Version) -> u8 {
        let total_codewords = version.codewords_count();
        let ec_total_blocks = self.ec_blocks_count(version);

        let blocks_in_group2 = total_codewords % ec_total_blocks as u16;

        blocks_in_group2 as u8
    }

    /// Returns the number of data codewords to use in each group 1 block
    pub fn data_codewords_in_group1_blocks(&self, version: &Version) -> u8 {
        let data_total_codewords = version.codewords_count() - self.ec_codewords_count(version);
        let ec_total_blocks = self.ec_blocks_count(version);

        let codewords_in_group1_blocks = (data_total_codewords / ec_total_blocks as u16) as u8;

        codewords_in_group1_blocks
    }

    /// Returns the number of data codewords to use in each group 2 block
    pub fn data_codewords_in_group2_blocks(&self, version: &Version) -> u8 {
        let data_total_codewords = version.codewords_count() - self.ec_codewords_count(version);
        let ec_total_blocks = self.ec_blocks_count(version);

        let codewords_in_group1_blocks = data_total_codewords / ec_total_blocks as u16;
        let codewords_in_group2_blocks = codewords_in_group1_blocks + 1;

        codewords_in_group2_blocks as u8
    }

    // seems like the groups are kinda pointless, we only really need to care about blocks
    // and the number of codewords in each block

    /// Returns the number of error correction codewords to use in each block
    pub fn codewords_in_blocks(&self, version: &Version) -> Vec<u8> {
        let mut codewords_in_blocks = Vec::new();

        for _ in 0..self.blocks_in_group1(version) {
            codewords_in_blocks.push(self.data_codewords_in_group1_blocks(version));
        }
        for _ in 0..self.blocks_in_group2(version) {
            codewords_in_blocks.push(self.data_codewords_in_group2_blocks(version));
        }

        codewords_in_blocks
    }

    /// The error-correction block that owns each codeword in the final
    /// interleaved stream.
    pub(crate) fn interleaved_codeword_blocks(&self, version: &Version) -> Vec<u8> {
        let data_codewords_in_blocks = self.codewords_in_blocks(version);
        let block_count = data_codewords_in_blocks.len();
        let error_correction_codewords_per_block =
            self.ec_codewords_count(version) / block_count as u16;
        let mut blocks = Vec::with_capacity(version.codewords_count() as usize);

        let longest_data_block = data_codewords_in_blocks.iter().copied().max().unwrap();
        for codeword_index in 0..longest_data_block {
            for (block_index, codeword_count) in data_codewords_in_blocks.iter().enumerate() {
                if codeword_index < *codeword_count {
                    blocks.push(block_index as u8);
                }
            }
        }
        for _ in 0..error_correction_codewords_per_block {
            blocks.extend((0..block_count).map(|block_index| block_index as u8));
        }

        debug_assert_eq!(blocks.len(), version.codewords_count() as usize);
        blocks
    }
}
