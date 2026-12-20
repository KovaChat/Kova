use gpui::{App, Bounds, Pixels, Size, WindowBounds, point, px, size};

const DEFAULT_SIZE: Size<Pixels> = size(px(1100.0), px(720.0));
const FRAME: Size<Pixels> = size(px(16.0), px(40.0));

pub fn bounds(remembered: Option<WindowBounds>, cx: &App) -> WindowBounds {
    let areas: Vec<_> = cx
        .primary_display()
        .into_iter()
        .chain(cx.displays())
        .map(|display| usable(display.bounds(), display.visible_bounds()))
        .collect();
    match remembered {
        None => WindowBounds::Windowed(fit(Bounds::centered(None, DEFAULT_SIZE, cx), &areas)),
        Some(WindowBounds::Windowed(bounds)) => WindowBounds::Windowed(fit(bounds, &areas)),
        Some(WindowBounds::Maximized(bounds)) => WindowBounds::Maximized(fit(bounds, &areas)),
        Some(WindowBounds::Fullscreen(bounds)) => WindowBounds::Fullscreen(fit(bounds, &areas)),
    }
}

fn usable(display: Bounds<Pixels>, mut visible: Bounds<Pixels>) -> Bounds<Pixels> {
    if !display.contains(&visible.origin) {
        visible.origin += display.origin;
    }
    visible
}

fn fit(window: Bounds<Pixels>, areas: &[Bounds<Pixels>]) -> Bounds<Pixels> {
    let shared = |area: &Bounds<Pixels>| {
        let shared = area.intersect(&window).size;
        f32::from(shared.width.max(px(0.0))) * f32::from(shared.height.max(px(0.0)))
    };
    let Some(area) = areas.iter().copied().reduce(|best, area| {
        if shared(&area) > shared(&best) {
            area
        } else {
            best
        }
    }) else {
        return window;
    };
    let size = window.size.min(&(area.size - FRAME));
    let place =
        |start: Pixels, length: Pixels, area_start: Pixels, area_length: Pixels, frame: Pixels| {
            let first = area_start + frame / 2.0;
            start.clamp(first, first + area_length - frame - length)
        };
    Bounds {
        origin: point(
            place(
                window.origin.x,
                size.width,
                area.origin.x,
                area.size.width,
                FRAME.width,
            ),
            place(
                window.origin.y,
                size.height,
                area.origin.y,
                area.size.height,
                FRAME.height,
            ),
        ),
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn a_window_and_its_frame_end_up_on_a_screen() {
        let small = rectangle(0.0, 0.0, 1024.0, 720.0);
        let second = rectangle(1024.0, 0.0, 1920.0, 1040.0);
        assert_eq!(
            fit(rectangle(0.0, 0.0, 1024.0, 720.0), &[small]),
            rectangle(8.0, 20.0, 1008.0, 680.0)
        );
        let placed = rectangle(1100.0, 100.0, 1100.0, 720.0);
        assert_eq!(fit(placed, &[small, second]), placed);
        assert_eq!(fit(placed, &[small]), rectangle(8.0, 20.0, 1008.0, 680.0));
        assert_eq!(fit(placed, &[]), placed);
    }
}
