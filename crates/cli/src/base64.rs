//! Bytes as letters, as headers and pictures in JSON have them.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn write(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for three in b.chunks(3) {
        let n = three.iter().fold(0u32, |n, &x| n << 8 | x as u32) << (8 * (3 - three.len()));
        for k in 0..4 {
            // Three bytes make four letters, and fewer bytes one letter more than there are of them.
            s.push(if k <= three.len() { LETTERS[(n >> (18 - 6 * k)) as usize & 63] as char } else { '=' });
        }
    }
    s
}

/// Nothing if there is anything else among the letters.
pub fn read(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for four in s.chunks(4) {
        let mut n = 0u32;
        for c in four {
            n = n << 6 | LETTERS.iter().position(|l| l == c)? as u32;
        }
        // One letter alone is less than a byte.
        let have = four.len().checked_sub(1).filter(|&h| h > 0)?;
        n <<= 6 * (4 - four.len());
        out.extend_from_slice(&n.to_be_bytes()[1..1 + have]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn letters_and_back() {
        for (b, s) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::write(b.as_bytes()), s);
            assert_eq!(super::read(s).as_deref(), Some(b.as_bytes()));
        }
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(super::read(&super::write(&all)), Some(all));
        assert_eq!(super::read("Zm9*"), None);
        assert_eq!(super::read("Z"), None);
    }
}
