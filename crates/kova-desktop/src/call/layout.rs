pub const TILE_ASPECT: f32 = 16.0 / 9.0;
const SIDE_BY_SIDE_SIZE: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub tile_width: f32,
    pub tile_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub stage_height: f32,
    pub strip_tile_width: f32,
}

pub fn grid(count: usize, width: f32, height: f32, gap: f32) -> Grid {
    let count = count.max(1);
    let options = (1..=count).map(|columns| {
        let rows = count.div_ceil(columns);
        let cell_width = (width - gap * (columns - 1) as f32) / columns as f32;
        let cell_height = (height - gap * (rows - 1) as f32) / rows as f32;
        let tile_width = cell_width.min(cell_height * TILE_ASPECT).max(0.0);
        Grid {
            columns,
            rows,
            tile_width,
            tile_height: tile_width / TILE_ASPECT,
        }
    });
    let by_size = |left: &Grid, right: &Grid| left.tile_width.total_cmp(&right.tile_width);
    let largest = options.clone().max_by(by_size).expect("one column fits");
    options
        .filter(|grid| grid.columns * grid.rows == count)
        .filter(|grid| grid.columns > largest.columns)
        .filter(|grid| grid.tile_width >= largest.tile_width * SIDE_BY_SIDE_SIZE)
        .max_by(by_size)
        .unwrap_or(largest)
}

pub fn focus(others: usize, height: f32, strip_height: f32, gap: f32) -> Focus {
    let strip = if others == 0 { 0.0 } else { strip_height + gap };
    Focus {
        stage_height: (height - strip).max(0.0),
        strip_tile_width: strip_height * TILE_ASPECT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: f32 = 8.0;

    #[test]
    fn one_tile_fills_the_limiting_side() {
        let wide = grid(1, 1600.0, 600.0, GAP);
        assert_eq!((wide.columns, wide.rows), (1, 1));
        assert_eq!(wide.tile_height, 600.0);
        let tall = grid(1, 800.0, 1200.0, GAP);
        assert_eq!(tall.tile_width, 800.0);
    }

    #[test]
    fn two_tiles_sit_side_by_side_unless_that_shrinks_them_a_lot() {
        assert_eq!(grid(2, 1068.0, 745.0, GAP).columns, 2);
        assert_eq!(grid(2, 700.0, 1000.0, GAP).columns, 1);
    }

    #[test]
    fn every_count_fits_inside_the_area() {
        for (width, height) in [(1280.0, 720.0), (1920.0, 600.0), (700.0, 1000.0)] {
            for count in 1..=25 {
                let layout = grid(count, width, height, GAP);
                assert!(
                    layout.columns * layout.rows >= count,
                    "{count} in {width}x{height}"
                );
                assert!(layout.columns * layout.rows - count < layout.columns);
                let used_width =
                    layout.tile_width * layout.columns as f32 + GAP * (layout.columns - 1) as f32;
                let used_height =
                    layout.tile_height * layout.rows as f32 + GAP * (layout.rows - 1) as f32;
                assert!(used_width <= width + 0.01 && used_height <= height + 0.01);
                assert!((layout.tile_width / layout.tile_height - TILE_ASPECT).abs() < 0.001);
            }
        }
    }

    #[test]
    fn columns_follow_the_shape_of_the_area() {
        let landscape = grid(4, 1600.0, 900.0, GAP);
        assert_eq!((landscape.columns, landscape.rows), (2, 2));
        let banner = grid(4, 2400.0, 300.0, GAP);
        assert_eq!((banner.columns, banner.rows), (4, 1));
        let portrait = grid(4, 600.0, 1400.0, GAP);
        assert_eq!((portrait.columns, portrait.rows), (1, 4));
        let crowd = grid(25, 1920.0, 1080.0, GAP);
        assert_eq!((crowd.columns, crowd.rows), (5, 5));
        let seven = grid(7, 1280.0, 720.0, GAP);
        assert_eq!((seven.columns, seven.rows), (3, 3));
    }

    #[test]
    fn focus_leaves_room_for_the_strip_only_when_others_exist() {
        let alone = focus(0, 800.0, 120.0, GAP);
        assert_eq!(alone.stage_height, 800.0);
        let shared = focus(3, 800.0, 120.0, GAP);
        assert_eq!(shared.stage_height, 800.0 - 120.0 - GAP);
        assert!((shared.strip_tile_width - 120.0 * TILE_ASPECT).abs() < 0.001);
        assert_eq!(focus(2, 50.0, 120.0, GAP).stage_height, 0.0);
    }
}
