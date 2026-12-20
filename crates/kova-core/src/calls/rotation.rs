use livekit::webrtc::prelude::{I420Buffer, VideoBuffer, VideoRotation};

#[derive(Clone, Copy)]
struct Plane {
    stride: usize,
    width: usize,
    height: usize,
}

pub(super) fn turned(buffer: I420Buffer, rotation: VideoRotation) -> I420Buffer {
    let (width, height) = (buffer.width(), buffer.height());
    let mut target = match rotation {
        VideoRotation::VideoRotation0 => return buffer,
        VideoRotation::VideoRotation180 => I420Buffer::new(width, height),
        VideoRotation::VideoRotation90 | VideoRotation::VideoRotation270 => {
            I420Buffer::new(height, width)
        }
    };
    let (from_y, from_u, from_v) = buffer.strides();
    let (to_y, to_u, to_v) = target.strides();
    let (y, u, v) = buffer.data();
    let (target_y, target_u, target_v) = target.data_mut();
    let luma = (width, height);
    let chroma = (width.div_ceil(2), height.div_ceil(2));
    for (source, from, output, to, (width, height)) in [
        (y, from_y, target_y, to_y, luma),
        (u, from_u, target_u, to_u, chroma),
        (v, from_v, target_v, to_v, chroma),
    ] {
        let plane = Plane {
            stride: from as usize,
            width: width as usize,
            height: height as usize,
        };
        turn(source, plane, output, to as usize, rotation);
    }
    target
}

fn turn(source: &[u8], plane: Plane, target: &mut [u8], stride: usize, rotation: VideoRotation) {
    let Plane { width, height, .. } = plane;
    let rows = source.chunks(plane.stride).take(height);
    for (row, pixels) in rows.enumerate() {
        let pixels = pixels[..width].iter().enumerate();
        match rotation {
            VideoRotation::VideoRotation0 => {}
            VideoRotation::VideoRotation90 => {
                pixels.for_each(|(column, pixel)| {
                    target[column * stride + height - 1 - row] = *pixel;
                });
            }
            VideoRotation::VideoRotation180 => {
                let start = (height - 1 - row) * stride;
                pixels.for_each(|(column, pixel)| target[start + width - 1 - column] = *pixel);
            }
            VideoRotation::VideoRotation270 => {
                pixels.for_each(|(column, pixel)| {
                    target[(width - 1 - column) * stride + row] = *pixel;
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(buffer: &I420Buffer) -> Vec<u8> {
        let stride = buffer.strides().0 as usize;
        let rows = buffer
            .data()
            .0
            .chunks(stride)
            .take(buffer.height() as usize);
        rows.flat_map(|row| row[..buffer.width() as usize].to_vec())
            .collect()
    }

    #[test]
    fn frames_turn_clockwise() {
        let picture = || {
            let mut buffer = I420Buffer::new(4, 2);
            let stride = buffer.strides().0 as usize;
            let y = buffer.data_mut().0;
            y[..4].copy_from_slice(&[1, 2, 3, 4]);
            y[stride..stride + 4].copy_from_slice(&[5, 6, 7, 8]);
            buffer
        };
        let quarter = turned(picture(), VideoRotation::VideoRotation90);
        assert_eq!((quarter.width(), quarter.height()), (2, 4));
        assert_eq!(luma(&quarter), [5, 1, 6, 2, 7, 3, 8, 4]);
        let half = turned(picture(), VideoRotation::VideoRotation180);
        assert_eq!(luma(&half), [8, 7, 6, 5, 4, 3, 2, 1]);
        let back = turned(picture(), VideoRotation::VideoRotation270);
        assert_eq!(luma(&back), [4, 8, 3, 7, 2, 6, 1, 5]);
    }
}
