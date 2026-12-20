const LUMA_SCALE: u16 = 220;
const LUMA_OFFSET: u16 = 16 << 8;
const CHROMA_SCALE: u16 = 225;
const CHROMA_OFFSET: u16 = 128 * (256 - CHROMA_SCALE) + 128;

pub(super) fn limit_range(nv12: &mut [u8], pixels: usize) {
    let (luma, chroma) = nv12.split_at_mut(pixels);
    for value in luma {
        *value = scaled(*value, LUMA_SCALE, LUMA_OFFSET);
    }
    for value in chroma {
        *value = scaled(*value, CHROMA_SCALE, CHROMA_OFFSET);
    }
}

fn scaled(value: u8, scale: u16, offset: u16) -> u8 {
    ((u16::from(value) * scale + offset) >> 8) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_range_colors_become_limited_range() {
        let mut nv12 = [0, 128, 255, 255, 128, 255];
        limit_range(&mut nv12, 4);
        assert_eq!(nv12, [16, 126, 235, 235, 128, 240]);
    }
}
