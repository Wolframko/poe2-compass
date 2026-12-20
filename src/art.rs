use crate::{atlas, builds::Step};
use rune::{El, Pixels, el};
use std::{cell::RefCell, collections::HashMap};

thread_local! { static CACHE:RefCell<HashMap<usize,Pixels>>=RefCell::new(HashMap::new()); }
static DDS: &[u8] = include_bytes!("../data/art.bin");
fn decode(key: usize) -> Pixels {
    let mut offset = 0;
    for &[id, n, b, len] in atlas::INDEX {
        if id == key {
            let blocks = n.div_ceil(4);
            let pitch = blocks * 16;
            let mut rgba = vec![0; pitch * blocks * 4];
            for (i, chunk) in DDS[offset..offset + len].chunks_exact(b).enumerate() {
                let dst = &mut rgba[i / blocks * 4 * pitch + i % blocks * 16..];
                if b == 8 {
                    bcdec_rs::bc1(chunk, dst, pitch)
                } else {
                    bcdec_rs::bc7(chunk, dst, pitch)
                }
            }
            if n % 4 != 0 {
                for y in 1..n {
                    rgba.copy_within(y * pitch..y * pitch + n * 4, y * n * 4)
                }
                rgba.truncate(n * n * 4)
            }
            let pixels = Pixels::new();
            pixels.set(n as u32, n as u32, rgba);
            return pixels;
        }
        offset += len;
    }
    panic!("Missing texture {key}")
}
fn image(id: usize, w: f32) -> El {
    CACHE.with(|db| {
        el().size(w, w)
            .pixels(db.borrow_mut().entry(id).or_insert_with(|| decode(id)))
    })
}
pub fn portrait(i: usize, size: f32) -> El {
    image(atlas::PORTRAITS[i], size)
}
pub fn gem(i: usize, g: usize, size: f32) -> El {
    image(atlas::SKILLS[i][g], size)
}
pub fn passive(n: &Step, w: f32) -> El {
    let id = match n.texture {
        0 => return el().size(w, w),
        v if v < 0 => 1000 - v,
        v => 2000 + v,
    };
    image(id as usize, w).radius(w * 0.5)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assets() {
        let mut len = 0;
        for &[id, _, _, size] in atlas::INDEX {
            let _ = decode(id);
            len += size;
        }
        assert_eq!(len, DDS.len())
    }
}
pub fn avatar(pic: usize, w: f32) -> El {
    image(4000 + pic, w).radius(w * 0.5)
}
