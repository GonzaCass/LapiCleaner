/// 16x16 retro-bit pixel art icon: magic cleaning broom + neon sparkles on obsidian tile.
pub const GRID_16: [&str; 16] = [
    "..bbbbbbbbbbbb..",
    ".b............b.",
    "b...s......hh..b",
    "b..sWs....hCh..b",
    "b...s....hCh...b",
    "b.......hCh....b",
    "b......mPm.....b",
    "b.....mPPm..c..b",
    "b....yyPm..cWc.b",
    "b...yGyGy...c..b",
    "b..yGyGyy......b",
    "b.yGyGyGy......b",
    "b.yGy.yG...s...b",
    "b..y..y...sWs..b",
    ".b.........s..b.",
    "..bbbbbbbbbbbb..",
];

fn palette(ch: u8) -> [u8; 4] {
    match ch {
        b'.' => [10, 12, 22, 255],      // deep obsidian tile background
        b'b' => [0, 229, 255, 255],     // retro neon cyan border
        b'h' => [124, 58, 237, 255],    // violet handle edge
        b'C' => [56, 189, 248, 255],    // bright sky handle core
        b'm' => [219, 39, 119, 255],    // vibrant magenta collar
        b'P' => [244, 114, 182, 255],   // hot pink highlight
        b'y' => [245, 158, 11, 255],    // amber/gold bristles
        b'G' => [253, 224, 71, 255],    // bright retro gold highlight
        b's' => [16, 185, 129, 255],    // neon emerald sparkle
        b'c' => [0, 229, 255, 255],     // neon cyan sparkle
        b'W' => [255, 255, 255, 255],   // crisp white sparkle core
        _ => [0, 0, 0, 0],
    }
}

/// Generates a crisp nearest-neighbor RGBA pixel buffer of size (16 * scale) x (16 * scale)
pub fn build_rgba_icon(scale: usize) -> (Vec<u8>, u32, u32) {
    let size = 16 * scale;
    let mut buf = vec![0u8; size * size * 4];
    for (gy, row) in GRID_16.iter().enumerate() {
        let bytes = row.as_bytes();
        for (gx, &ch) in bytes.iter().enumerate() {
            // Transparent outer corners for rounded pixel tile
            let is_corner = (gy == 0 || gy == 15) && (gx < 2 || gx > 13)
                || (gy == 1 || gy == 14) && (gx == 0 || gx == 15);
            let rgba = if is_corner { [0, 0, 0, 0] } else { palette(ch) };
            for sy in 0..scale {
                for sx in 0..scale {
                    let px = gx * scale + sx;
                    let py = gy * scale + sy;
                    let idx = (py * size + px) * 4;
                    buf[idx..idx + 4].copy_from_slice(&rgba);
                }
            }
        }
    }
    (buf, size as u32, size as u32)
}
