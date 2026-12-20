use std::sync::Arc;

use crate::{MediaRef, gifs::media::MXC_SCHEME};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncryptedGif {
    pub media: MediaRef,
    pub synced: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gif {
    pub url: Arc<str>,
    pub src: Arc<str>,
    pub width: u32,
    pub height: u32,
    pub klipy_slug: Option<Arc<str>>,
    pub unavailable: bool,
    pub encrypted: Option<EncryptedGif>,
}

impl Gif {
    pub(crate) fn encrypted(media: MediaRef, width: u32, height: u32, synced: bool) -> Self {
        Self {
            url: media.key.clone(),
            src: media.key.clone(),
            width,
            height,
            klipy_slug: None,
            unavailable: false,
            encrypted: Some(EncryptedGif { media, synced }),
        }
    }

    pub fn is_on_this_device_only(&self) -> bool {
        self.encrypted
            .as_ref()
            .is_some_and(|encrypted| !encrypted.synced)
    }

    pub fn is_unencrypted_copy(&self) -> bool {
        self.url != self.src && self.url.starts_with(MXC_SCHEME) && self.src.starts_with(MXC_SCHEME)
    }
}

#[cfg(test)]
pub(crate) fn gif(url: &str) -> Gif {
    Gif {
        url: url.into(),
        src: url.into(),
        width: 100,
        height: 100,
        klipy_slug: None,
        unavailable: false,
        encrypted: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_unencrypted_copies_are_told_apart() {
        let copy = Gif {
            src: "mxc://localhost/copy".into(),
            ..gif("mxc://localhost/encrypted")
        };
        assert!(copy.is_unencrypted_copy());
        let rehosted = Gif {
            src: "mxc://localhost/copy".into(),
            ..gif("https://cdn.discordapp.com/a.gif")
        };
        assert!(!rehosted.is_unencrypted_copy());
        assert!(!gif("mxc://localhost/plain").is_unencrypted_copy());
    }
}
