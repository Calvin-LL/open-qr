use crate::generate::{canvas::Direction2, version::Version};

impl Version {
    const FINDER_PATTERN_SIZE: u8 = 7;

    // Returns an array containing the positions of each finder pattern.
    // Each array's element represent the top-left point of the pattern as (x, y) coordinates
    pub fn finder_pattern_positions(&self) -> Vec<(u8, u8, Direction2)> {
        vec![
            (0, 0, Direction2::TopLeft),
            (
                self.pixel_size() - Self::FINDER_PATTERN_SIZE,
                0,
                Direction2::TopRight,
            ),
            (
                0,
                self.pixel_size() - Self::FINDER_PATTERN_SIZE,
                Direction2::BottomLeft,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::Version;

    #[test]
    fn test_finder_pattern_positions() {
        for i in 1..=40 {
            let version = Version::try_from(i).unwrap();
            let positions = version.finder_pattern_positions();
            assert_eq!(positions.len(), 3);

            for position in positions {
                assert!(position.0 < version.pixel_size());
                assert!(position.1 < version.pixel_size());
            }
        }
    }
}
