use std::{pin::pin, time::Duration};

use futures_util::future::{Either, select};
use gpui::Context;

use crate::{
    chat::ChatView,
    multimedia::{Playback, Update},
};

use super::Player;

const AUDIO_TICK: Duration = Duration::from_millis(250);
const RELEASE_AFTER: Duration = Duration::from_secs(5);

impl ChatView {
    pub(super) fn start_pipeline(&mut self, cx: &mut Context<Self>) {
        let Some((player, path)) = self
            .player
            .as_mut()
            .and_then(|player| player.path.clone().map(|path| (player, path)))
        else {
            return;
        };
        match Playback::start(&path, player.frame_size, player.position_ms) {
            Some(playback) => {
                playback.set_volume(self.volume.level);
                playback.set_muted(self.volume.muted);
                let updates = playback.updates();
                player._updates = Some(cx.spawn(async move |this, cx| {
                    loop {
                        let ticking = this
                            .read_with(cx, |this, _| {
                                this.player.as_ref().is_some_and(Player::needs_tick)
                            })
                            .unwrap_or(false);
                        let update = if ticking {
                            let timer = cx.background_executor().timer(AUDIO_TICK);
                            match select(pin!(updates.next()), pin!(timer)).await {
                                Either::Left((update, _)) => update,
                                Either::Right(_) => Update::default(),
                            }
                        } else {
                            updates.next().await
                        };
                        if this
                            .update(cx, |this, cx| this.player_update(update, cx))
                            .is_err()
                        {
                            return;
                        }
                    }
                }));
                player.playback = Some(playback);
            }
            None => player.failed = true,
        }
        cx.notify();
    }

    pub(super) fn release_when_idle(&mut self, cx: &mut Context<Self>) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        player._release = (!player.playing && player.playback.is_some()).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(RELEASE_AFTER).await;
                let _ = this.update(cx, |this, _| {
                    if let Some(player) = this.player.as_mut() {
                        player._updates = None;
                        player.playback = None;
                    }
                });
            })
        });
    }
}
