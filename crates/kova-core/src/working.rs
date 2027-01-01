use std::{
    convert::Infallible,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use tokio::sync::{Notify, mpsc::UnboundedSender};

use crate::{
    AccountCommand, AdminCommand, BridgeCommand, EmailCommand, EmojiCommand, Event, ExploreCommand,
    IdentityCommand, MembershipChange, NotificationCommand, PolicyCommand, ProfileCommand,
    RoomCommand, SecurityCommand, ServerCommand, clock::now_ms,
};

const PATIENCE: Duration = Duration::from_millis(400);
const LONGEST_WAIT: Duration = Duration::from_secs(90);

static NEXT_ID: AtomicU64 = AtomicU64::new(0);
static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub label: Arc<str>,
    pub can_cancel: bool,
    pub since_ms: u64,
}

impl Work {
    pub fn elapsed_ms(&self) -> u64 {
        now_ms().saturating_sub(self.since_ms)
    }
}

struct Running {
    id: u64,
    label: Arc<str>,
    since_ms: u64,
    shown: bool,
    cancel: Option<Arc<Notify>>,
}

impl Running {
    fn work(&self) -> Work {
        Work {
            label: self.label.clone(),
            can_cancel: self.cancel.is_some(),
            since_ms: self.since_ms,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unfinished {
    Cancelled,
    TooLong,
}

pub(crate) struct Working {
    id: u64,
    events: UnboundedSender<Event>,
}

pub(crate) trait Labelled {
    fn label(&self) -> Option<&'static str>;
}

pub(crate) fn cancel_shown() {
    let running = RUNNING.lock().expect("running work lock");
    let shown = running.iter().rev().find(|work| work.shown);
    if let Some(cancel) = shown.and_then(|work| work.cancel.as_ref()) {
        cancel.notify_one();
    }
}

pub(crate) fn start(work: &impl Labelled, events: &UnboundedSender<Event>) -> Option<Working> {
    work.label().map(|label| Working::start(label, events))
}

impl Working {
    pub fn start(label: &'static str, events: &UnboundedSender<Event>) -> Self {
        Self::begin(label, None, events)
    }

    pub async fn limited<T>(
        label: &'static str,
        events: &UnboundedSender<Event>,
        work: impl Future<Output = T>,
    ) -> Result<T, Unfinished> {
        let cancel = Arc::new(Notify::new());
        let _working = Self::begin(label, Some(cancel.clone()), events);
        tokio::select! {
            done = work => Ok(done),
            () = cancel.notified() => Err(Unfinished::Cancelled),
            () = kova_platform::time::sleep(LONGEST_WAIT) => Err(Unfinished::TooLong),
        }
    }

    pub async fn named_later<T>(
        label: &'static str,
        name: impl Future<Output = Option<Arc<str>>>,
        events: &UnboundedSender<Event>,
        work: impl Future<Output = T>,
    ) -> Result<T, Unfinished> {
        let cancel = Arc::new(Notify::new());
        let working = Self::begin(label, Some(cancel.clone()), events);
        let naming = async {
            if let Some(name) = name.await {
                working.rename(format!("{label} {name}").into());
            }
            std::future::pending::<Infallible>().await
        };
        tokio::select! {
            done = work => Ok(done),
            () = cancel.notified() => Err(Unfinished::Cancelled),
            never = naming => match never {},
        }
    }

    fn rename(&self, label: Arc<str>) {
        let mut running = RUNNING.lock().expect("running work lock");
        if let Some(work) = running.iter_mut().find(|work| work.id == self.id) {
            work.label = label;
        }
        let shown = running.iter().rev().find(|work| work.shown);
        if let Some(work) = shown.filter(|work| work.id == self.id) {
            let _ = self.events.send(Event::Working(Some(work.work())));
        }
    }

    fn begin(
        label: &'static str,
        cancel: Option<Arc<Notify>>,
        events: &UnboundedSender<Event>,
    ) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        RUNNING.lock().expect("running work lock").push(Running {
            id,
            label: label.into(),
            since_ms: now_ms(),
            shown: false,
            cancel,
        });
        let late = events.clone();
        kova_platform::task::spawn(async move {
            kova_platform::time::sleep(PATIENCE).await;
            let mut running = RUNNING.lock().expect("running work lock");
            if let Some(work) = running.iter_mut().find(|work| work.id == id) {
                work.shown = true;
                let _ = late.send(Event::Working(Some(work.work())));
            }
        });
        Self {
            id,
            events: events.clone(),
        }
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().expect("running work lock");
        let Some(index) = running.iter().position(|work| work.id == self.id) else {
            return;
        };
        if running.remove(index).shown {
            let left = running.iter().rev().find(|work| work.shown);
            let _ = self.events.send(Event::Working(left.map(Running::work)));
        }
    }
}

impl Labelled for MembershipChange {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Join(_) | Self::JoinAddress(_) | Self::FollowUpgrade(_) => Some("Joining"),
            Self::Leave(_) => Some("Leaving"),
            Self::Knock { .. } => Some("Asking to join"),
            Self::StartDirect(_) => Some("Opening the conversation"),
            Self::Kick { .. } => Some("Removing"),
            Self::Ban { .. } => Some("Banning"),
            Self::MarkRead(_) | Self::MarkSpaceRead(_) => None,
        }
    }
}

impl Labelled for PolicyCommand {
    fn label(&self) -> Option<&'static str> {
        Some(match self {
            Self::Create { .. } => "Creating the list",
            Self::Subscribe(_) => "Loading the list",
            Self::Unsubscribe(_) | Self::RemoveRule(_) => "Removing",
            Self::AddRule { .. } => "Adding the rule",
        })
    }
}

impl Labelled for AccountCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Load | Self::LoadSupport => None,
            Self::ChangePassword { .. } => Some("Changing your password"),
            Self::AddEmail(_) | Self::AddPhone { .. } => Some("Adding the contact"),
            Self::RemoveContact(_) => Some("Removing the contact"),
            Self::SetInvitesBlocked(_) => Some("Saving"),
            Self::Deactivate { .. } => Some("Deactivating your account"),
            Self::OpenPage(_) => Some("Opening the page"),
        }
    }
}

impl Labelled for AdminCommand {
    fn label(&self) -> Option<&'static str> {
        Some(match self {
            Self::Load(_) => "Looking up the account",
            Self::SetLocked { .. } | Self::SetSuspended { .. } => "Saving",
        })
    }
}

impl Labelled for EmailCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Load => None,
            Self::Set { .. } => Some("Saving"),
        }
    }
}

impl Labelled for BridgeCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Disconnect { .. } => Some("Disconnecting"),
            Self::Load | Self::Connect { .. } | Self::Answer(_) | Self::Cancel => None,
        }
    }
}

impl Labelled for IdentityCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Load => None,
            Self::Enter(_) => Some("Reading the terms"),
            Self::Accept => Some("Connecting"),
            Self::Disconnect => Some("Disconnecting"),
            Self::InviteEmail { .. } | Self::InvitePhone { .. } => Some("Sending the invite"),
            Self::Publish(_) | Self::PublishPhone { .. } => Some("Publishing"),
            Self::Unpublish(_) => Some("Removing"),
        }
    }
}

impl Labelled for RoomCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Preview(_) => Some("Looking up the address"),
            Self::FindDate { .. } => Some("Looking for the date"),
            Self::Forget(_) | Self::RemoveAddress { .. } => Some("Removing"),
            Self::Upgrade { .. } => Some("Upgrading the room"),
            Self::AddAddress { .. } => Some("Adding the address"),
            Self::SetMainAddress { .. }
            | Self::SetListed { .. }
            | Self::SetServerAccess { .. }
            | Self::SetPolicyServer { .. }
            | Self::SavePlaces(_)
            | Self::SetPlace { .. } => Some("Saving"),
            Self::MakeLink { .. } => Some("Making the link"),
            Self::Report { .. } => Some("Sending the report"),
            Self::Answer { .. } => Some("Sending"),
            Self::LoadPlaces
            | Self::LoadVersions
            | Self::LoadAddresses(_)
            | Self::LoadServerAccess(_)
            | Self::LoadPolicyServer(_)
            | Self::Peek { .. }
            | Self::SetMarkedUnread { .. } => None,
        }
    }
}

impl Labelled for ExploreCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::FindOnNetwork { .. } => Some("Searching"),
            _ => None,
        }
    }
}

impl Labelled for EmojiCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::EnablePack { .. } | Self::EditPack { .. } => Some("Saving the pack"),
            Self::CreatePack { .. } => Some("Creating the pack"),
            Self::CopyEmoji { keep: true, .. } => Some("Copying the emoji"),
            Self::CopyEmoji { keep: false, .. } => Some("Moving the emoji"),
            _ => None,
        }
    }
}

impl Labelled for NotificationCommand {
    fn label(&self) -> Option<&'static str> {
        Some("Saving")
    }
}

impl Labelled for ProfileCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::LoadCard { .. }
            | Self::WatchPresence(_)
            | Self::PausePresence(_)
            | Self::LoadOwn
            | Self::SetPresence { .. } => None,
            _ => Some("Saving your profile"),
        }
    }
}

impl Labelled for ServerCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::CreateServer { .. } => Some("Creating the space"),
            Self::CreateRoom { .. } | Self::CreateChannel { .. } => Some("Creating the room"),
            Self::SetEventLevel { .. }
            | Self::SetTopic { .. }
            | Self::SaveSettings { .. }
            | Self::ApplyToSpace { .. }
            | Self::SaveCustomRoles { .. }
            | Self::SetLevel { .. }
            | Self::SetPermission { .. }
            | Self::RepairLevels(_)
            | Self::AllowCalls(_) => Some("Saving"),
            Self::Invite { .. } => Some("Sending the invites"),
            Self::MoveChannel { .. } | Self::MoveServer { .. } => Some("Moving"),
            Self::Moderate { .. } => Some("Applying"),
            Self::DeleteChannel { .. } => Some("Deleting the room"),
            Self::LeaveServer { .. } => Some("Leaving the space"),
            Self::LoadEventLevels(_)
            | Self::LoadSettings(_)
            | Self::LoadRoles { .. }
            | Self::LoadSpaceRoles(_)
            | Self::LoadMemberList(_)
            | Self::FindMembers { .. }
            | Self::CheckMembers { .. }
            | Self::LoadPeople { .. } => None,
        }
    }
}

impl Labelled for SecurityCommand {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::ChangeRecoveryKey => Some("Making a new recovery key"),
            Self::ResetEncryption { .. } => Some("Resetting encryption"),
            Self::RenameDevice { .. } => Some("Renaming"),
            Self::SignOut { .. } => Some("Logging out the device"),
            Self::MakeLoginCode => Some("Making a login code"),
            Self::VerifyOwnDevice(_) | Self::VerifyUser(_) | Self::Accept(_) => {
                Some("Starting the verification")
            }
            Self::ExportKeys { .. } => Some("Exporting your keys"),
            Self::ImportKeys { .. } => Some("Importing your keys"),
            Self::SetKeyBackup(_) => Some("Changing the key backup"),
            Self::SetVerifiedOnly(_) => Some("Reconnecting"),
            Self::ShowRecoveryKey
            | Self::LoadDevices
            | Self::UseEmoji(_)
            | Self::ScanImage { .. }
            | Self::ScanCode { .. }
            | Self::ScanWithCamera(_)
            | Self::StopCamera
            | Self::Confirm(_)
            | Self::Mismatch(_)
            | Self::Cancel(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;

    use super::*;

    #[tokio::test]
    async fn only_slow_work_is_announced_and_its_end_too() {
        let (events, mut received) = mpsc::unbounded_channel();
        drop(Working::start("Quick", &events));
        let slow = Working::start("Slow", &events);
        kova_platform::time::sleep(PATIENCE * 2).await;
        drop(slow);
        drop(events);
        let mut seen = Vec::new();
        while let Some(Event::Working(label)) = received.recv().await {
            seen.push(label.map(|work| work.label.to_string()));
        }
        assert_eq!(seen, [Some("Slow".to_owned()), None]);
    }

    #[tokio::test]
    async fn joining_shows_its_name_and_can_be_cancelled() {
        let (events, mut received) = mpsc::unbounded_channel();
        let work = kova_platform::task::spawn(async move {
            let name = async { Some(Arc::from("Garden")) };
            Working::named_later("Joining", name, &events, std::future::pending::<()>()).await
        });
        let Some(Event::Working(Some(shown))) = received.recv().await else {
            unreachable!("slow work is announced");
        };
        assert!(shown.can_cancel);
        assert_eq!(&*shown.label, "Joining Garden");
        cancel_shown();
        assert_eq!(work.await.unwrap(), Err(Unfinished::Cancelled));
    }
}
