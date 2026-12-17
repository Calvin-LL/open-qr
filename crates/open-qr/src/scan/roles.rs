use crate::scan::{
    ModuleRole,
    wxing::{qrcode::version::Version, result::DecodeResult},
};

/// What each module of a decoded code is for, row by row.
pub fn module_roles(code: &DecodeResult) -> Vec<ModuleRole> {
    let version = Version::for_number(code.qrcode_version).expect("decoded QR version");
    let n = (17 + 4 * code.qrcode_version) as usize;
    // modules without a role yet hold data, handed out below
    let mut roles = vec![None; n * n];
    let mut region = |x: usize, y: usize, w: usize, h: usize, role: ModuleRole| {
        for row in y..y + h {
            roles[row * n + x..row * n + x + w].fill(Some(role));
        }
    };
    region(0, 0, 8, 8, ModuleRole::Finder);
    region(n - 8, 0, 8, 8, ModuleRole::Finder);
    region(0, n - 8, 8, 8, ModuleRole::Finder);
    region(8, 6, n - 16, 1, ModuleRole::Timing);
    region(6, 8, 1, n - 16, ModuleRole::Timing);
    for &y in version.alignment_pattern_centers {
        for &x in version.alignment_pattern_centers {
            let (x, y) = (x as usize, y as usize);
            if (y == 6 && (x == 6 || x == n - 7)) || (x == 6 && y == n - 7) {
                continue;
            }
            region(x - 2, y - 2, 5, 5, ModuleRole::Alignment);
        }
    }
    if code.qrcode_version >= 7 {
        region(n - 11, 0, 3, 6, ModuleRole::Version);
        region(0, n - 11, 6, 3, ModuleRole::Version);
    }
    for i in 0..=8 {
        if i != 6 {
            roles[i * n + 8] = Some(ModuleRole::Format);
            roles[8 * n + i] = Some(ModuleRole::Format);
        }
    }
    for i in 0..8 {
        roles[8 * n + n - 1 - i] = Some(ModuleRole::Format);
        roles[(n - 1 - i) * n + 8] = Some(ModuleRole::Format);
    }
    roles[(n - 8) * n + 8] = Some(ModuleRole::DarkModule);

    // The decoded bytes are in message order, but the symbol stores them
    // spread over its error correction blocks: the first codeword of every
    // block, then the second of every block, and so on.
    let level = ["L", "M", "Q", "H"]
        .iter()
        .position(|&name| name == code.ec_level)
        .expect("decoded QR error correction level");
    let mut blocks = Vec::new();
    let mut offset = 0;
    for group in version.ec_blocks[level].ec_blocks {
        for _ in 0..group.count {
            blocks.push((offset, group.data_codewords as usize));
            offset += group.data_codewords as usize;
        }
    }
    let longest = blocks.iter().map(|&(_, length)| length).max().unwrap_or(0);
    let stored_order: Vec<usize> = (0..longest)
        .flat_map(|i| {
            blocks
                .iter()
                .filter(move |&&(_, length)| i < length)
                .map(move |&(start, _)| start + i)
        })
        .collect();

    let total_bits = version.total_codewords() as usize * 8;
    let used_bits = code.segments.last().map_or(0, |segment| segment.end);
    let data_role = |bit: usize| {
        let segment = code.segments.partition_point(|segment| segment.end <= bit);
        if code.segments.get(segment).is_some_and(|s| bit >= s.start) {
            ModuleRole::Segment(segment as u16)
        } else if bit < used_bits + 4 {
            ModuleRole::Terminator
        } else {
            ModuleRole::Padding
        }
    };
    let mut bit = 0;
    let mut right = n - 1;
    let mut upward = true;
    while right > 0 {
        if right == 6 {
            right -= 1;
        }
        for row in 0..n {
            let y = if upward { n - 1 - row } else { row };
            for x in [right, right - 1] {
                let role = &mut roles[y * n + x];
                if role.is_some() {
                    continue;
                }
                *role = Some(match stored_order.get(bit / 8) {
                    Some(codeword) => data_role(codeword * 8 + bit % 8),
                    None if bit < total_bits => ModuleRole::ErrorCorrection,
                    None => ModuleRole::Remainder,
                });
                bit += 1;
            }
        }
        right = right.saturating_sub(2);
        upward = !upward;
    }
    roles
        .into_iter()
        .map(|role| role.expect("the zigzag visits every data module"))
        .collect()
}
