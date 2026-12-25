//! Minimal, bounds-checked ELF reader: only what the 16 KB page check needs
//! (program headers and their alignment). It does not resolve symbols or sections.

/// Result of checking one shared library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfAlignment {
    /// Smallest `p_align` over PT_LOAD segments.
    pub min_load_align: u64,
    pub is_64bit: bool,
}

pub const PAGE_16K: u64 = 16 * 1024;

/// Reads the program headers of an ELF file and returns the smallest PT_LOAD
/// alignment. Returns None if the bytes are not a well-formed ELF file.
pub fn load_alignment(data: &[u8]) -> Option<ElfAlignment> {
    if data.len() < 0x34 || &data[0..4] != b"\x7fELF" {
        return None;
    }
    let is_64bit = match data[4] {
        1 => false,
        2 => true,
        _ => return None,
    };
    let le = match data[5] {
        1 => true,
        2 => false,
        _ => return None,
    };
    let u16_at = |off: usize| -> Option<u16> {
        let b: [u8; 2] = data.get(off..off.checked_add(2)?)?.try_into().ok()?;
        Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let u32_at = |off: usize| -> Option<u32> {
        let b: [u8; 4] = data.get(off..off.checked_add(4)?)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    };
    let u64_at = |off: usize| -> Option<u64> {
        let b: [u8; 8] = data.get(off..off.checked_add(8)?)?.try_into().ok()?;
        Some(if le { u64::from_le_bytes(b) } else { u64::from_be_bytes(b) })
    };
    let (phoff, phentsize, phnum) = if is_64bit {
        (u64_at(0x20)?, u16_at(0x36)? as u64, u16_at(0x38)? as u64)
    } else {
        (u32_at(0x1C)? as u64, u16_at(0x2A)? as u64, u16_at(0x2C)? as u64)
    };
    let min_entsize = if is_64bit { 56 } else { 32 };
    if phnum == 0 || phentsize < min_entsize || phnum > 4096 {
        return None;
    }
    let mut min_align: Option<u64> = None;
    for i in 0..phnum {
        let base = usize::try_from(phoff.checked_add(i.checked_mul(phentsize)?)?).ok()?;
        let p_type = u32_at(base)?;
        if p_type != 1 {
            continue; // not PT_LOAD
        }
        let align = if is_64bit { u64_at(base.checked_add(0x30)?)? } else { u32_at(base.checked_add(0x1C)?)? as u64 };
        min_align = Some(min_align.map_or(align, |m| m.min(align)));
    }
    Some(ElfAlignment { min_load_align: min_align?, is_64bit })
}

/// Builds a tiny synthetic 64-bit little-endian ELF with PT_LOAD segments of
/// the given alignments. Used by tests and fixtures.
pub fn synthetic_elf64(aligns: &[u64]) -> Vec<u8> {
    let phoff: u64 = 64;
    let phentsize: u16 = 56;
    let mut v = vec![0u8; 64 + aligns.len() * 56];
    v[0..4].copy_from_slice(b"\x7fELF");
    v[4] = 2; // 64-bit
    v[5] = 1; // little endian
    v[6] = 1;
    v[0x10..0x12].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
    v[0x12..0x14].copy_from_slice(&183u16.to_le_bytes()); // EM_AARCH64
    v[0x20..0x28].copy_from_slice(&phoff.to_le_bytes());
    v[0x34..0x36].copy_from_slice(&64u16.to_le_bytes());
    v[0x36..0x38].copy_from_slice(&phentsize.to_le_bytes());
    v[0x38..0x3A].copy_from_slice(&(aligns.len() as u16).to_le_bytes());
    for (i, a) in aligns.iter().enumerate() {
        let base = 64 + i * 56;
        v[base..base + 4].copy_from_slice(&1u32.to_le_bytes());
        v[base + 0x30..base + 0x38].copy_from_slice(&a.to_le_bytes());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_alignment() {
        let a = load_alignment(&synthetic_elf64(&[16384, 16384])).unwrap();
        assert_eq!(a.min_load_align, 16384);
        assert!(a.is_64bit);
        let b = load_alignment(&synthetic_elf64(&[65536, 4096])).unwrap();
        assert_eq!(b.min_load_align, 4096);
    }

    #[test]
    fn rejects_malformed() {
        assert!(load_alignment(b"").is_none());
        assert!(load_alignment(b"\x7fELF").is_none());
        let mut bad = synthetic_elf64(&[4096]);
        bad.truncate(80); // program header cut short
        assert!(load_alignment(&bad).is_none());
        let mut huge = synthetic_elf64(&[4096]);
        huge[0x20..0x28].copy_from_slice(&u64::MAX.to_le_bytes()); // overflowing offset
        assert!(load_alignment(&huge).is_none());
    }
}
