use std::ops::Range;

const MIN_RATIO: f32 = 0.3;
const MAX_RATIO: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Default)]
pub struct Masonry {
    pub rects: Vec<Rect>,
    columns: Vec<Vec<usize>>,
    pub height: f32,
}

impl Masonry {
    pub fn compute(
        sizes: impl Iterator<Item = (u32, u32)>,
        width: f32,
        tile_size: f32,
        gap: f32,
    ) -> Self {
        let column_count = (((width + gap) / (tile_size + gap)).floor() as usize).max(1);
        let column_width =
            ((width - gap * (column_count - 1) as f32) / column_count as f32).max(0.0);
        let mut heights = vec![0.0f32; column_count];
        let mut columns = vec![Vec::new(); column_count];
        let rects = sizes
            .enumerate()
            .map(|(index, (gif_width, gif_height))| {
                let ratio = if gif_width > 0 && gif_height > 0 {
                    gif_height as f32 / gif_width as f32
                } else {
                    1.0
                };
                let height = (column_width * ratio.clamp(MIN_RATIO, MAX_RATIO)).round();
                let column = shortest(&heights);
                let rect = Rect {
                    x: column as f32 * (column_width + gap),
                    y: heights[column],
                    width: column_width,
                    height,
                    column,
                };
                heights[column] += height + gap;
                columns[column].push(index);
                rect
            })
            .collect::<Vec<_>>();
        let tallest = heights.iter().copied().fold(0.0, f32::max);
        Self {
            height: if rects.is_empty() {
                0.0
            } else {
                (tallest - gap).max(0.0)
            },
            rects,
            columns,
        }
    }

    pub fn visible(&self, range: Range<f32>) -> impl Iterator<Item = usize> + '_ {
        self.columns.iter().flat_map(move |column| {
            let start = column.partition_point(|index| {
                let rect = &self.rects[*index];
                rect.y + rect.height < range.start
            });
            column[start..]
                .iter()
                .copied()
                .take_while(move |index| self.rects[*index].y < range.end)
        })
    }

    pub fn neighbour(&self, from: usize, direction: Direction) -> usize {
        let Some(rect) = self.rects.get(from) else {
            return from;
        };
        let column = &self.columns[rect.column];
        let position = column.iter().position(|index| *index == from).unwrap_or(0);
        match direction {
            Direction::Up => position.checked_sub(1).map_or(from, |above| column[above]),
            Direction::Down => column.get(position + 1).copied().unwrap_or(from),
            Direction::Left | Direction::Right => {
                let target = if direction == Direction::Left {
                    rect.column.checked_sub(1)
                } else {
                    Some(rect.column + 1)
                };
                let Some(target) = target.and_then(|target| self.columns.get(target)) else {
                    return from;
                };
                let center = rect.y + rect.height / 2.0;
                let distance = |index: &usize| {
                    let other = &self.rects[*index];
                    (other.y + other.height / 2.0 - center).abs()
                };
                target
                    .iter()
                    .copied()
                    .reduce(|best, index| {
                        if distance(&index) < distance(&best) {
                            index
                        } else {
                            best
                        }
                    })
                    .unwrap_or(from)
            }
        }
    }
}

fn shortest(heights: &[f32]) -> usize {
    heights
        .iter()
        .enumerate()
        .fold((0, f32::INFINITY), |(best, lowest), (index, height)| {
            if *height < lowest {
                (index, *height)
            } else {
                (best, lowest)
            }
        })
        .0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_go_into_the_shortest_column_with_clamped_ratios() {
        let sizes = [(100, 100), (100, 50), (100, 1000), (0, 0), (100, 10)];
        let masonry = Masonry::compute(sizes.into_iter(), 420.0, 200.0, 20.0);
        let rects = &masonry.rects;
        assert_eq!(
            rects[0],
            Rect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 200.0,
                column: 0
            }
        );
        assert_eq!(
            rects[1],
            Rect {
                x: 220.0,
                y: 0.0,
                width: 200.0,
                height: 100.0,
                column: 1
            }
        );
        assert_eq!(rects[2].column, 1);
        assert_eq!(rects[2].y, 120.0);
        assert_eq!(rects[2].height, 600.0);
        assert_eq!(rects[3].column, 0);
        assert_eq!(rects[3].height, 200.0);
        assert_eq!(rects[4].height, 60.0);
        assert_eq!(masonry.height, 720.0);
    }

    #[test]
    fn narrow_containers_keep_one_column() {
        let masonry = Masonry::compute([(10, 10)].into_iter(), 50.0, 180.0, 8.0);
        assert_eq!(masonry.rects[0].width, 50.0);
        assert_eq!(
            Masonry::compute(std::iter::empty(), 500.0, 180.0, 8.0).height,
            0.0
        );
    }

    #[test]
    fn neighbours_follow_columns_and_nearest_centers() {
        let sizes = [(100, 100), (100, 50), (100, 50), (100, 100), (100, 100)];
        let masonry = Masonry::compute(sizes.into_iter(), 200.0, 100.0, 0.0);
        assert_eq!(masonry.neighbour(0, Direction::Down), 3);
        assert_eq!(masonry.neighbour(3, Direction::Up), 0);
        assert_eq!(masonry.neighbour(0, Direction::Up), 0);
        assert_eq!(masonry.neighbour(0, Direction::Right), 1);
        assert_eq!(masonry.neighbour(3, Direction::Right), 4);
        assert_eq!(masonry.neighbour(1, Direction::Right), 1);
        assert_eq!(masonry.neighbour(4, Direction::Left), 3);
    }

    #[test]
    fn only_tiles_overlapping_the_range_are_visible() {
        let sizes = [(100, 100); 8];
        let masonry = Masonry::compute(sizes.into_iter(), 200.0, 100.0, 0.0);
        let mut visible: Vec<usize> = masonry.visible(150.0..250.0).collect();
        visible.sort_unstable();
        assert_eq!(visible, [2, 3, 4, 5]);
    }
}
