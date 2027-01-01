use std::sync::Arc;

use crate::js;

/// Something that lives on the side of the browser. Only its number crosses over, which any
/// thread may hold.
#[derive(Debug)]
struct Held(u32);

impl Drop for Held {
    fn drop(&mut self) {
        js::release(self.0);
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Object(Arc<Held>);

impl Object {
    pub fn new(id: u32) -> Self {
        Self(Arc::new(Held(id)))
    }

    pub fn id(&self) -> u32 {
        self.0.0
    }
}

impl PartialEq for Object {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}
