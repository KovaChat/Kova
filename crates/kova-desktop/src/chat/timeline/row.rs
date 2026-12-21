use std::{rc::Rc, sync::Arc};

use gpui::SharedString;
use jiff::tz::TimeZone;
use kova_core::{
    AlbumPart, Audio, Emoji, Gallery, GalleryItem, MediaRef, MediaVisibility, Message, MessageBody,
    MessageId, NicknameMap, PreviewLink, Reply, SendState, Sticker, Video, one_line,
    shortcode_from_file_name,
};

use crate::{
    avatar::Avatar,
    chat::{
        media,
        player::{self, AudioInfo, VideoInfo},
        slides::SlideMedia,
        thread::SummaryRow,
    },
    emoji::CopySource,
    theme,
};

use super::{
    format_time, notes,
    poll::PollRow,
    rich::{self, RenderedText},
    time_format,
};

pub struct MessageRow {
    pub id: MessageId,
    pub own: bool,
    pub deleted: bool,
    pub plain: SharedString,
    pub links: Vec<PreviewLink>,
    pub media: MediaVisibility,
    pub sent_album: Option<AlbumPart>,
    pub album: Option<AlbumPart>,
    pub caption: Option<RenderedText>,
    pub sender_id: Arc<str>,
    pub sender_name: SharedString,
    pub(super) sender_color: u32,
    pub avatar: Avatar,
    pub(super) mentions_me: bool,
    pub(super) timestamp_ms: u64,
    pub time: SharedString,
    pub content: Content,
    pub(super) body_color: u32,
    pub(super) state: SendState,
    pub(super) problem: Option<SharedString>,
    pub(super) uploading: Option<u8>,
    pub(super) warning: Option<&'static str>,
    pub(super) forwarded: Option<SharedString>,
    pub editable: bool,
    pub(super) read_by: Vec<Arc<str>>,
    pub(super) edited: bool,
    pub(super) reply: Option<ReplyPreview>,
    pub(super) reactions: Vec<ReactionChip>,
    pub thread: Option<SummaryRow>,
}

pub enum Content {
    Rich(RenderedText),
    Notice(SharedString),
    Deleted {
        by: Option<Arc<str>>,
        reason: Option<SharedString>,
    },
    Image {
        media: MediaRef,
        name: SharedString,
        file_size: SharedString,
        size: Option<(u32, u32)>,
        animated: bool,
        blurhash: Option<Arc<str>>,
        sticker: bool,
    },
    Video(Rc<VideoInfo>),
    Audio(Rc<AudioInfo>),
    File {
        media: MediaRef,
        name: SharedString,
        size: SharedString,
    },
    Gallery(Box<GalleryRow>),
    Poll(Box<PollRow>),
    Location {
        text: SharedString,
        map: Option<SharedString>,
    },
}

pub struct GalleryRow {
    pub(super) slides: Vec<GalleryMedia>,
    pub(super) files: Vec<GalleryFile>,
}

pub struct GalleryMedia {
    pub(super) item: usize,
    pub media: SlideMedia,
}

pub enum GalleryFile {
    Audio {
        item: usize,
        audio: Rc<AudioInfo>,
    },
    File {
        media: MediaRef,
        name: SharedString,
        size: SharedString,
    },
}

impl GalleryRow {
    fn new(gallery: Gallery) -> Self {
        let mut row = Self {
            slides: Vec::new(),
            files: Vec::new(),
        };
        for (item, found) in gallery.items.into_iter().enumerate() {
            match found {
                GalleryItem::Image(image) => row.slides.push(GalleryMedia {
                    item,
                    media: SlideMedia::Picture {
                        name: image.name.into(),
                        size: image.width.zip(image.height),
                        animated: image.animated,
                        media: image.media,
                    },
                }),
                GalleryItem::Video(video) => row.slides.push(GalleryMedia {
                    item,
                    media: SlideMedia::Video(Rc::new(video_info(video))),
                }),
                GalleryItem::Audio(audio) => row.files.push(GalleryFile::Audio {
                    item,
                    audio: Rc::new(audio_info(audio)),
                }),
                GalleryItem::File(file) => row.files.push(GalleryFile::File {
                    size: media::size_label(file.size),
                    name: file.name.into(),
                    media: file.media,
                }),
            }
        }
        row
    }

    pub fn slides(&self) -> impl Iterator<Item = &SlideMedia> {
        self.slides.iter().map(|slide| &slide.media)
    }

    pub fn picture_name(&self, item: usize) -> Option<SharedString> {
        self.slides.iter().find_map(|slide| match &slide.media {
            SlideMedia::Picture { name, .. } if slide.item == item => Some(name.clone()),
            _ => None,
        })
    }

    pub fn media_key(&self, item: usize) -> Option<&str> {
        let video = self.slides.iter().find_map(|slide| match &slide.media {
            SlideMedia::Video(video) if slide.item == item => Some(&*video.media.key),
            _ => None,
        });
        video.or_else(|| {
            self.files.iter().find_map(|file| match file {
                GalleryFile::Audio { item: at, audio } if *at == item => Some(&*audio.media.key),
                _ => None,
            })
        })
    }
}

pub fn video_info(video: Video) -> VideoInfo {
    let name = SharedString::from(video.name);
    VideoInfo {
        size: video.width.zip(video.height),
        idle: idle_label(video.duration_ms, &name),
        name,
        file_size: media::size_label(video.size),
        duration_ms: video.duration_ms,
        poster: video.poster,
        media: video.media,
    }
}

pub fn audio_info(audio: Audio) -> AudioInfo {
    let name = SharedString::from(audio.name);
    AudioInfo {
        idle: if audio.voice {
            player::duration_label(audio.duration_ms)
        } else {
            idle_label(audio.duration_ms, &SharedString::default())
        },
        name,
        file_size: media::size_label(audio.size),
        duration_ms: audio.duration_ms,
        bars: audio.waveform.as_deref().map(player::voice_bars),
        voice: audio.voice,
        media: audio.media,
    }
}

pub(super) struct ReplyPreview {
    pub event_id: Arc<str>,
    pub sender_id: Option<Arc<str>>,
    pub sender_name: SharedString,
    pub text: SharedString,
}

pub(super) struct ReactionChip {
    pub emoji: Emoji,
    pub label: SharedString,
    pub count: SharedString,
    pub mine: bool,
    pub senders: Arc<[Arc<str>]>,
}

impl MessageRow {
    pub fn can_edit(&self) -> bool {
        self.editable
            && match &self.content {
                Content::Poll(poll) => poll.is_open(),
                _ => !self.plain.is_empty(),
            }
    }

    pub fn shown_time(&self) -> SharedString {
        self.time.clone()
    }

    pub fn rich(&self) -> Option<&RenderedText> {
        match &self.content {
            Content::Rich(text) => Some(text),
            _ => self.caption.as_ref(),
        }
    }

    pub fn sticker(&self) -> Option<CopySource> {
        let Content::Image {
            media,
            size,
            sticker: true,
            ..
        } = &self.content
        else {
            return None;
        };
        if media.hidden {
            return None;
        }
        Some(CopySource::sticker(&Sticker {
            emoji: Emoji {
                key: media.key.clone(),
                shortcode: Some(shortcode_from_file_name(&self.plain).into()),
                media: Some(media.clone()),
            },
            body: self.plain.to_string().into(),
            width: size.map(|size| size.0),
            height: size.map(|size| size.1),
            mimetype: None,
        }))
    }

    pub fn copy_sources(&self) -> Vec<CopySource> {
        self.sticker()
            .into_iter()
            .chain(self.custom_emoji().into_iter().map(CopySource::emoji))
            .collect()
    }

    fn custom_emoji(&self) -> Vec<Emoji> {
        let inline = match &self.content {
            Content::Rich(text) => text
                .emoticons()
                .map(|(media, alt)| Emoji::from_key(&media.key, Some(alt)))
                .collect(),
            _ => Vec::new(),
        };
        let mut found: Vec<Emoji> = Vec::new();
        for emoji in inline.into_iter().chain(
            self.reactions
                .iter()
                .filter(|reaction| {
                    reaction
                        .emoji
                        .media
                        .as_ref()
                        .is_some_and(|media| !media.hidden)
                })
                .map(|reaction| reaction.emoji.clone()),
        ) {
            if !found.contains(&emoji) {
                found.push(emoji);
            }
        }
        found
    }

    pub(super) fn new(
        message: Message,
        zone: &TimeZone,
        clock_24h: bool,
        nicknames: &NicknameMap,
    ) -> Self {
        let source = match &message.body {
            MessageBody::Image(image) => image.caption.as_ref(),
            MessageBody::Video(video) => video.caption.as_ref(),
            MessageBody::Audio(audio) => audio.caption.as_ref(),
            MessageBody::File(file) => file.caption.as_ref(),
            MessageBody::Gallery(gallery) => gallery.caption.as_ref(),
            _ => None,
        };
        let caption = source.map(|caption| rich::prepare(caption, nicknames));
        let caption_text = source.map(|caption| rich::plain(caption));
        let deleted = matches!(message.body, MessageBody::Redacted(_));
        let (content, plain, color) = match message.body {
            MessageBody::Text { plain, rich } => (
                Content::Rich(rich::prepare(&rich, nicknames)),
                SharedString::from(plain),
                if message.notice {
                    theme::TEXT_SECONDARY
                } else {
                    theme::TEXT
                },
            ),
            MessageBody::Image(image) => (
                Content::Image {
                    name: image.name.to_string().into(),
                    file_size: media::size_label(image.size),
                    size: image.width.zip(image.height),
                    animated: image.animated,
                    blurhash: image.blurhash,
                    media: image.media,
                    sticker: image.sticker,
                },
                if image.sticker {
                    image.name.to_string().into()
                } else {
                    SharedString::default()
                },
                theme::TEXT,
            ),
            MessageBody::Video(video) => (
                Content::Video(Rc::new(video_info(video))),
                SharedString::default(),
                theme::TEXT,
            ),
            MessageBody::Audio(audio) => (
                Content::Audio(Rc::new(audio_info(audio))),
                SharedString::default(),
                theme::TEXT,
            ),
            MessageBody::File(file) => (
                Content::File {
                    size: media::size_label(file.size),
                    name: file.name.into(),
                    media: file.media,
                },
                SharedString::default(),
                theme::TEXT,
            ),
            MessageBody::Gallery(gallery) => (
                Content::Gallery(Box::new(GalleryRow::new(gallery))),
                SharedString::default(),
                theme::TEXT,
            ),
            MessageBody::Poll(poll) => (
                Content::Poll(Box::new(PollRow::new(poll))),
                SharedString::default(),
                theme::TEXT,
            ),
            MessageBody::Location { place, text } => (
                Content::Location {
                    text: text.into(),
                    map: place.map(notes::map_link),
                },
                SharedString::default(),
                theme::TEXT,
            ),
            MessageBody::Undecryptable(reason) => (
                Content::Notice(notes::undecryptable(reason).into()),
                SharedString::default(),
                theme::MUTED,
            ),
            MessageBody::Redacted(deletion) => (
                Content::Deleted {
                    reason: notes::reason(&deletion),
                    by: deletion.by.filter(|by| *by != message.sender_id),
                },
                SharedString::default(),
                theme::MUTED,
            ),
            MessageBody::Unsupported => (
                Content::Notice("Kova can't show this message.".into()),
                SharedString::default(),
                theme::MUTED,
            ),
        };
        let plain = caption_text.unwrap_or(plain);
        let body_color = match message.state {
            SendState::Sending => theme::DIM,
            SendState::Failed => theme::ERROR,
            SendState::Sent => color,
        };
        Self {
            id: message.id,
            own: message.own,
            deleted,
            links: message.links,
            media: message.media,
            sent_album: message.album,
            album: message.album,
            caption,
            plain,
            sender_color: theme::sender_color(&message.sender_id),
            avatar: Avatar::new(&message.sender_id, message.sender_avatar),
            mentions_me: message.mentions_me,
            sender_id: message.sender_id,
            sender_name: message.sender_name.into(),
            timestamp_ms: message.timestamp_ms,
            time: format_time(message.timestamp_ms, time_format(clock_24h), zone),
            content,
            body_color,
            state: message.state,
            problem: message.failure.map(SharedString::from),
            uploading: message.upload_percent,
            warning: message.warning.map(notes::warning),
            forwarded: message
                .forwarded
                .map(|forwarded| notes::forwarded(&forwarded, nicknames)),
            editable: message.editable,
            read_by: message.read_by,
            edited: message.edited,
            reply: message.reply.map(reply_preview),
            thread: message
                .thread
                .map(|summary| SummaryRow::new(summary, zone, time_format(clock_24h))),
            reactions: message
                .reactions
                .into_iter()
                .map(|reaction| ReactionChip {
                    label: one_line(&reaction.key).into(),
                    count: reaction.count.to_string().into(),
                    emoji: Emoji {
                        key: reaction.key,
                        shortcode: None,
                        media: reaction.media,
                    },
                    mine: reaction.mine,
                    senders: reaction.senders,
                })
                .collect(),
        }
    }
}

fn idle_label(duration_ms: Option<u64>, fallback: &SharedString) -> SharedString {
    match duration_ms {
        Some(duration) => format!("0:00 / {}", player::duration_label(Some(duration))).into(),
        None => fallback.clone(),
    }
}

fn reply_preview(reply: Reply) -> ReplyPreview {
    ReplyPreview {
        event_id: reply.event_id,
        sender_id: reply.sender_id,
        sender_name: reply
            .sender_name
            .map_or_else(|| "Someone".into(), Into::into),
        text: reply.text.map_or_else(
            || "Loading the original message".into(),
            |text| text.lines().next().unwrap_or_default().to_string().into(),
        ),
    }
}
