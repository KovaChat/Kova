use gpui::Window;

#[derive(Default)]
pub struct Screen {
    covered: bool,
    taken: bool,
}

impl Screen {
    pub fn cover(&mut self, covered: bool, window: &Window) {
        if covered == self.covered {
            return;
        }
        self.covered = covered;
        let toggles = if covered {
            self.taken = !window.is_fullscreen();
            self.taken
        } else {
            std::mem::take(&mut self.taken) && window.is_fullscreen()
        };
        if toggles {
            window.toggle_fullscreen();
        }
    }
}
