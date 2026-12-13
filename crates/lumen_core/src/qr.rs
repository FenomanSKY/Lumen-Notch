// [Diubah oleh Gemini - 2026-12-09] Encoder QR Code 100% Pure Rust (Version 1-4, Byte Mode, ECC-L, GF(256) Reed-Solomon) untuk LAN Transfer HP tanpa crate eksternal

/// Matriks QR Code persegi (`size x size`, `true` = modul hitam).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.modules.get(y * self.size + x).copied().unwrap_or(false)
    }
}

/// Spesifikasi QR Versi 1..=4 Level ECC-L (1 blok RS, kapasitas hingga 78 byte — cukup untuk URL LAN `/u/<token>`).
struct VersionSpec {
    version: usize,
    size: usize,
    data_codewords: usize,
    ecc_codewords: usize,
    align_pos: Option<usize>,
}

const SPECS: [VersionSpec; 4] = [
    VersionSpec {
        version: 1,
        size: 21,
        data_codewords: 19,
        ecc_codewords: 7,
        align_pos: None,
    },
    VersionSpec {
        version: 2,
        size: 25,
        data_codewords: 34,
        ecc_codewords: 10,
        align_pos: Some(18),
    },
    VersionSpec {
        version: 3,
        size: 29,
        data_codewords: 55,
        ecc_codewords: 15,
        align_pos: Some(22),
    },
    VersionSpec {
        version: 4,
        size: 33,
        data_codewords: 80,
        ecc_codewords: 20,
        align_pos: Some(26),
    },
];

/// Mengkodekan teks UTF-8/URL (hingga 78 byte) menjadi matriks QR Code valid (ISO/IEC 18004 ECC-L).
pub fn encode_qr(text: &str) -> Option<QrMatrix> {
    let payload = text.as_bytes();
    let spec = SPECS
        .iter()
        .find(|s| payload.len() + 2 <= s.data_codewords)?;

    // 1. Susun bitstream mode Byte (0100) + panjang 8-bit + data + terminator + padding 0xEC/0x11
    let mut bits: Vec<bool> = Vec::with_capacity(spec.data_codewords * 8);
    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, payload.len() as u32, 8);
    for &b in payload {
        push_bits(&mut bits, u32::from(b), 8);
    }
    let cap_bits = spec.data_codewords * 8;
    bits.extend(std::iter::repeat_n(false, 4.min(cap_bits.saturating_sub(bits.len()))));
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }
    let mut data = Vec::with_capacity(spec.data_codewords);
    for chunk in bits.chunks(8) {
        let mut byte = 0u8;
        for &bit in chunk {
            byte = (byte << 1) | u8::from(bit);
        }
        data.push(byte);
    }
    let pad_bytes = [0xECu8, 0x11u8];
    let mut p_idx = 0usize;
    while data.len() < spec.data_codewords {
        data.push(pad_bytes[p_idx % 2]);
        p_idx += 1;
    }

    // 2. Hitung Reed-Solomon ECC pada GF(256) polinomial primitif 0x11D
    let ecc = reed_solomon(&data, spec.ecc_codewords);
    let mut all_bytes = data;
    all_bytes.extend_from_slice(&ecc);

    // 3. Tempatkan pola fungsi (Finder, Timing, Alignment, Dark Module, Format placeholder)
    let n = spec.size;
    let mut grid = vec![false; n * n];
    let mut is_func = vec![false; n * n];

    place_finder(&mut grid, &mut is_func, n, 0, 0);
    place_finder(&mut grid, &mut is_func, n, n - 7, 0);
    place_finder(&mut grid, &mut is_func, n, 0, n - 7);

    // Timing patterns
    for i in 8..(n - 8) {
        let dark = i % 2 == 0;
        set_func(&mut grid, &mut is_func, n, i, 6, dark);
        set_func(&mut grid, &mut is_func, n, 6, i, dark);
    }

    // Alignment pattern untuk versi >= 2
    if let Some(pos) = spec.align_pos {
        for dy in -2_isize..=2 {
            for dx in -2_isize..=2 {
                let dark = dx.abs().max(dy.abs()) != 1;
                set_func(
                    &mut grid,
                    &mut is_func,
                    n,
                    (pos as isize + dx) as usize,
                    (pos as isize + dy) as usize,
                    dark,
                );
            }
        }
    }

    // Dark module wajib di (8, 4*version + 9)
    set_func(&mut grid, &mut is_func, n, 8, 4 * spec.version + 9, true);

    // Reservasi bit informasi format
    for i in 0..9 {
        if i != 6 {
            is_func[8 * n + i] = true;
            is_func[i * n + 8] = true;
        }
    }
    for i in 0..8 {
        is_func[8 * n + (n - 1 - i)] = true;
        is_func[(n - 1 - i) * n + 8] = true;
    }

    // 4. Isi bit data + ECC secara zig-zag dari kanan-bawah ke kiri
    let mut bit_idx = 0usize;
    let total_bits = all_bytes.len() * 8;
    let mut col = n as isize - 1;
    let mut upward = true;
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..n {
            let y = if upward { n - 1 - step } else { step };
            for dx in 0..2 {
                let x = (col - dx) as usize;
                let idx = y * n + x;
                if !is_func[idx] {
                    let bit = if bit_idx < total_bits {
                        ((all_bytes[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    grid[idx] = bit;
                    bit_idx += 1;
                }
            }
        }
        col -= 2;
        upward = !upward;
    }

    // 5. Terapkan Mask 0 ((x + y) % 2 == 0) + Format Info ECC-L Mask 0 (15-bit BCH: 0x77C4)
    // Mask 0 standar (EC=01, Mask=000 -> data=01000, BCH+XOR 101010000010010 = 0b111011111000100 = 0x77C4)
    for y in 0..n {
        for x in 0..n {
            let idx = y * n + x;
            if !is_func[idx] && (x + y) % 2 == 0 {
                grid[idx] = !grid[idx];
            }
        }
    }
    write_format_bits(&mut grid, n, 0x77C4);

    Some(QrMatrix {
        size: n,
        modules: grid,
    })
}

fn push_bits(out: &mut Vec<bool>, val: u32, count: u8) {
    for i in (0..count).rev() {
        out.push(((val >> i) & 1) != 0);
    }
}

fn set_func(grid: &mut [bool], is_func: &mut [bool], n: usize, x: usize, y: usize, dark: bool) {
    let idx = y * n + x;
    grid[idx] = dark;
    is_func[idx] = true;
}

fn place_finder(grid: &mut [bool], is_func: &mut [bool], n: usize, ox: usize, oy: usize) {
    for dy in -1_isize..=7 {
        for dx in -1_isize..=7 {
            let x = ox as isize + dx;
            let y = oy as isize + dy;
            if x < 0 || y < 0 || x >= n as isize || y >= n as isize {
                continue;
            }
            let in_box = (0..=6).contains(&dx) && (0..=6).contains(&dy);
            let dark = in_box
                && (dx == 0
                    || dx == 6
                    || dy == 0
                    || dy == 6
                    || ((2..=4).contains(&dx) && (2..=4).contains(&dy)));
            set_func(grid, is_func, n, x as usize, y as usize, dark);
        }
    }
}

fn write_format_bits(grid: &mut [bool], n: usize, fmt: u16) {
    // Bit 14 (MSB) -> 0 (LSB)
    let bit = |i: usize| ((fmt >> (14 - i)) & 1) != 0;
    // Sekitar finder kiri-atas
    let coords_tl = [
        (0, 8),
        (1, 8),
        (2, 8),
        (3, 8),
        (4, 8),
        (5, 8),
        (7, 8),
        (8, 8),
        (8, 7),
        (8, 5),
        (8, 4),
        (8, 3),
        (8, 2),
        (8, 1),
        (8, 0),
    ];
    for (i, &(x, y)) in coords_tl.iter().enumerate() {
        grid[y * n + x] = bit(i);
    }
    // Sekitar finder kiri-bawah & kanan-atas
    for i in 0..7 {
        grid[(n - 1 - i) * n + 8] = bit(i);
    }
    for i in 7..15 {
        grid[8 * n + (n - 15 + i)] = bit(i);
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    res
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for (i, &coeff) in poly.iter().enumerate() {
            next[i] ^= coeff;
            next[i + 1] ^= gf_mul(coeff, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn reed_solomon(data: &[u8], degree: usize) -> Vec<u8> {
    let gen = rs_generator(degree);
    let mut rem = vec![0u8; degree];
    for &b in data {
        let factor = b ^ rem[0];
        rem.rotate_left(1);
        rem[degree - 1] = 0;
        for i in 0..degree {
            rem[i] ^= gf_mul(gen[i + 1], factor);
        }
    }
    rem
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_lan_transfer_url_into_valid_qr_matrix() {
        let qr = encode_qr("http://192.168.1.12:8731/u/a8f4c1").expect("encode QR");
        assert!(qr.size == 25 || qr.size == 29);
        assert_eq!(qr.modules.len(), qr.size * qr.size);
        // Cek finder pattern pojok kiri-atas (7x7: tepi gelap, pusat 3x3 gelap)
        assert!(qr.get(0, 0));
        assert!(qr.get(6, 0));
        assert!(qr.get(3, 3));
        assert!(!qr.get(1, 1));
    }
}
