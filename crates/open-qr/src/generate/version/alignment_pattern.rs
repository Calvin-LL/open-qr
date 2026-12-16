use crate::generate::{
    canvas::{Direction2, Vertex, VertexLike},
    version::Version,
};

// Alignment pattern are fixed reference pattern in defined positions
// in a matrix symbology, which enables the decode software to re-synchronize
// the coordinate mapping of the image modules in the event of moderate amounts
// of distortion of the image.

// Alignment patterns are present only in QR Code symbols of version 2 or larger
// and their number depends on the symbol version.

impl Version {
    /// Calculate the row/column coordinates of the center module of each alignment pattern
    /// for the specified QR Code version.

    /// The alignment patterns are positioned symmetrically on either side of the diagonal
    /// running from the top left corner of the symbol to the bottom right corner.

    /// Since positions are symmetrical only half of the coordinates are returned.
    /// Each item of the array will represent in turn the x and y coordinate.
    fn alignment_pattern_1d_coords(&self) -> Vec<u8> {
        let number = *self as u8;
        if number == 1 {
            return Vec::new();
        }

        let pos_count = (number / 7) + 2;
        let size = self.pixel_size();
        let intervals = if size == 145 {
            26
        } else {
            let divisor = (2 * pos_count - 2) as f64;
            let quotient = (size as f64 - 13.0) / divisor;
            (quotient.ceil() as u8) * 2
        };

        let mut positions = vec![size - 7]; // Last coord is always (size - 7)

        for i in 1..(pos_count - 1) {
            positions.push(positions[i as usize - 1] - intervals);
        }

        positions.push(6); // First coord is always 6

        positions.reverse();
        positions
    }

    // Returns an array containing the positions of each alignment pattern.
    // Each array's element represent the center point of the pattern as (x, y) coordinates

    // Coordinates are calculated expanding the row/column coordinates returned by {@link getRowColCoords}
    // and filtering out the items that overlaps with finder pattern

    // @example
    // For a Version 7 symbol {@link getRowColCoords} returns values 6, 22 and 38.
    // The alignment patterns, therefore, are to be centered on (row, column)
    // positions (6,22), (22,6), (22,22), (22,38), (38,22), (38,38).
    // Note that the coordinates (6,6), (6,38), (38,6) are occupied by finder patterns
    // and are not therefore used for alignment patterns.

    // let pos = getPositions(7)
    // // [[6,22], [22,6], [22,22], [22,38], [38,22], [38,38]]
    pub fn alignment_pattern_positions(&self) -> Vec<(u8, u8, Direction2)> {
        let mut coords = Vec::new();
        let pos = self.alignment_pattern_1d_coords();
        let pos_length = pos.len();

        let center_pos = (pos_length as f32 - 1.0) / 2.0;

        for i in 0..pos_length {
            for j in 0..pos_length {
                // Skip if position is occupied by finder patterns
                if (i == 0 && j == 0) || // top-left
                    (i == 0 && j == pos_length - 1) || // bottom-left
                    (i == pos_length - 1 && j == 0)
                // top-right
                {
                    continue;
                }

                coords.push((
                    pos[i],
                    pos[j],
                    Vertex::new(i as f32, j as f32)
                        .relative_to_2(&Vertex::new(center_pos, center_pos)),
                ));
            }
        }

        coords
    }
}

#[cfg(test)]
mod tests {
    use super::Version;

    /// Row/column coordinates of the center module of each alignment pattern.
    /// Each sub-array refers to a qr code version.
    const EXPECTED_POSITION_TABLE: &[&[u8]] = &[
        &[],                             // version 1
        &[6, 18],                        // version 2
        &[6, 22],                        // version 3
        &[6, 26],                        // version 4
        &[6, 30],                        // version 5
        &[6, 34],                        // version 6
        &[6, 22, 38],                    // version 7
        &[6, 24, 42],                    // version 8
        &[6, 26, 46],                    // version 9
        &[6, 28, 50],                    // version 10
        &[6, 30, 54],                    // version 11
        &[6, 32, 58],                    // version 12
        &[6, 34, 62],                    // version 13
        &[6, 26, 46, 66],                // version 14
        &[6, 26, 48, 70],                // version 15
        &[6, 26, 50, 74],                // version 16
        &[6, 30, 54, 78],                // version 17
        &[6, 30, 56, 82],                // version 18
        &[6, 30, 58, 86],                // version 19
        &[6, 34, 62, 90],                // version 20
        &[6, 28, 50, 72, 94],            // version 21
        &[6, 26, 50, 74, 98],            // version 22
        &[6, 30, 54, 78, 102],           // version 23
        &[6, 28, 54, 80, 106],           // version 24
        &[6, 32, 58, 84, 110],           // version 25
        &[6, 30, 58, 86, 114],           // version 26
        &[6, 34, 62, 90, 118],           // version 27
        &[6, 26, 50, 74, 98, 122],       // version 28
        &[6, 30, 54, 78, 102, 126],      // version 29
        &[6, 26, 52, 78, 104, 130],      // version 30
        &[6, 30, 56, 82, 108, 134],      // version 31
        &[6, 34, 60, 86, 112, 138],      // version 32
        &[6, 30, 58, 86, 114, 142],      // version 33
        &[6, 34, 62, 90, 118, 146],      // version 34
        &[6, 30, 54, 78, 102, 126, 150], // version 35
        &[6, 24, 50, 76, 102, 128, 154], // version 36
        &[6, 28, 54, 80, 106, 132, 158], // version 37
        &[6, 32, 58, 84, 110, 136, 162], // version 38
        &[6, 26, 54, 82, 110, 138, 166], // version 39
        &[6, 30, 58, 86, 114, 142, 170], // version 40
    ];

    #[test]
    fn test_alignment_pattern_1d_coords() {
        for i in 1..=40 {
            let version = Version::try_from(i).unwrap();
            let coords = version.alignment_pattern_1d_coords();
            let expected = EXPECTED_POSITION_TABLE[i as usize - 1];
            assert_eq!(
                coords, expected,
                "Version {} should have correct 1D coordinates",
                i
            );
        }
    }

    #[test]
    fn test_alignment_pattern_positions() {
        for i in 1..=40 {
            let version = Version::try_from(i).unwrap();
            let positions = version.alignment_pattern_positions();
            let expected_positions = EXPECTED_POSITION_TABLE[i as usize - 1];
            let expected_length = if expected_positions.is_empty() {
                0
            } else {
                expected_positions.len().pow(2) - 3
            };

            assert_eq!(
                positions.len(),
                expected_length,
                "Version {} should have correct number of alignment pattern positions",
                i
            );

            // For each coord value check if it's present in the expected coords table
            for position in positions {
                assert!(
                    expected_positions.contains(&position.0),
                    "Version {}: row coordinate {} not in expected positions",
                    i,
                    position.0
                );
                assert!(
                    expected_positions.contains(&position.1),
                    "Version {}: column coordinate {} not in expected positions",
                    i,
                    position.1
                );
            }
        }
    }
}
