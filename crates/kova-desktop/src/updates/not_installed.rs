use kova_core::UpdateChannel;

pub enum Installer {}

pub fn run_hooks() -> bool {
    false
}

impl Installer {
    pub fn find() -> Option<Self> {
        None
    }

    pub fn fetch(&self, _: &str) -> Result<Option<String>, String> {
        match *self {}
    }

    pub fn install(&self, _: UpdateChannel, _: &[&str]) -> Result<bool, String> {
        match *self {}
    }
}
