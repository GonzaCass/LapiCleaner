use std::fs;
use std::path::Path;

const GRID_16: [&str; 16] = [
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
        b'.' => [10, 12, 22, 255],
        b'b' => [0, 229, 255, 255],
        b'h' => [124, 58, 237, 255],
        b'C' => [56, 189, 248, 255],
        b'm' => [219, 39, 119, 255],
        b'P' => [244, 114, 182, 255],
        b'y' => [245, 158, 11, 255],
        b'G' => [253, 224, 71, 255],
        b's' => [16, 185, 129, 255],
        b'c' => [0, 229, 255, 255],
        b'W' => [255, 255, 255, 255],
        _ => [0, 0, 0, 0],
    }
}

fn write_ico_32(path: &Path) {
    let scale = 2usize; // 32x32 crisp pixel art
    let w = 16 * scale;
    let h = 16 * scale;

    // Build 32-bit BGRA DIB (bottom-up) + AND mask
    let dib_header_size = 40u32;
    let pixel_bytes = (w * h * 4) as u32;
    let and_row_bytes = (((w + 31) / 32) * 4) as usize;
    let and_bytes = (and_row_bytes * h) as u32;
    let image_size = dib_header_size + pixel_bytes + and_bytes;

    let mut ico = Vec::with_capacity(22 + image_size as usize);
    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&1u16.to_le_bytes()); // count = 1
    // ICONDIRENTRY
    ico.push(w as u8);
    ico.push(h as u8);
    ico.push(0); // color count
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&image_size.to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes()); // offset

    // BITMAPINFOHEADER
    ico.extend_from_slice(&dib_header_size.to_le_bytes());
    ico.extend_from_slice(&(w as i32).to_le_bytes());
    ico.extend_from_slice(&((h * 2) as i32).to_le_bytes()); // height * 2 for XOR+AND
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bitcount
    ico.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    ico.extend_from_slice(&(pixel_bytes + and_bytes).to_le_bytes());
    ico.extend_from_slice(&0i32.to_le_bytes());
    ico.extend_from_slice(&0i32.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());

    // Pixels bottom-up BGRA
    for py in (0..h).rev() {
        let gy = py / scale;
        let row = GRID_16[gy].as_bytes();
        for px in 0..w {
            let gx = px / scale;
            let is_corner = (gy == 0 || gy == 15) && (gx < 2 || gx > 13)
                || (gy == 1 || gy == 14) && (gx == 0 || gx == 15);
            let [r, g, b, a] = if is_corner { [0, 0, 0, 0] } else { palette(row[gx]) };
            ico.extend_from_slice(&[b, g, r, a]);
        }
    }

    // AND mask (all zeros since alpha channel handles transparency)
    ico.resize(ico.len() + and_bytes as usize, 0);

    let _ = fs::write(path, ico);
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let ico_path = Path::new("assets/icon.ico");
    write_ico_32(ico_path);

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "LapiCleaner");
        res.set("FileDescription", "LapiCleaner - Limpieza y Optimización para Windows");
        let _ = res.compile();
    }
}
