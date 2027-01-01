#[cfg(target_family = "wasm")]
use std::{
    cell::RefCell,
    sync::{Arc, Weak},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
};

use async_trait::async_trait;
use matrix_sdk::{
    ClientBuildError,
    config::StoreConfig,
    cross_process_lock::CrossProcessLockConfig,
    ruma::{
        EventId, MilliSecondsSinceUnixEpoch, OwnedEventId, OwnedRoomId, OwnedTransactionId,
        OwnedUserId, RoomId, TransactionId, UserId,
        events::{
            AnyGlobalAccountDataEvent, AnyRoomAccountDataEvent, GlobalAccountDataEventType,
            RoomAccountDataEventType, StateEventType,
            presence::PresenceEvent,
            receipt::{Receipt, ReceiptThread, ReceiptType},
        },
        profile::UserProfile,
        serde::Raw,
    },
};
#[cfg(not(target_family = "wasm"))]
use matrix_sdk::{
    SqliteCryptoStore, SqliteEventCacheStore, SqliteMediaStore, SqliteStateStore, SqliteStoreConfig,
};
#[cfg(target_family = "wasm")]
use matrix_sdk_base::crypto::{OlmMachine, OlmMachineBuilder, store::CryptoStore as _};
use matrix_sdk_base::{
    MinimalRoomMemberEvent, RoomInfo, RoomMemberships, StateChanges, StateStore, StateStoreDataKey,
    StateStoreDataValue,
    crypto::CollectStrategy,
    deserialized_responses::{DisplayName, RawAnySyncOrStrippedState},
    store::{
        ChildTransactionId, DependentQueuedRequest, DependentQueuedRequestKind, QueueWedgeError,
        QueuedRequest, QueuedRequestKind, RoomLoadSettings, SentRequestKey,
        StoredThreadSubscription,
    },
};
#[cfg(target_family = "wasm")]
use matrix_sdk_indexeddb::{
    IndexeddbCryptoStore, IndexeddbEventCacheStore, IndexeddbMediaStore, IndexeddbStateStore,
    IndexeddbStores,
};

use crate::recipients;

// The send queue of the SDK takes the first message of this list and stops when
// it failed for good. With the failed ones last, only a lost connection stops it.
#[derive(Debug)]
struct FailedLast<S>(S);

// After a new login the SDK sends these again, so they keep their place.
fn failed_for_good(request: &QueuedRequest) -> bool {
    !matches!(
        request.error,
        None | Some(QueueWedgeError::ExpiredAccessToken)
    )
}

pub(crate) async fn open(
    directory: &Path,
    passphrase: &str,
) -> Result<(StoreConfig, CollectStrategy), ClientBuildError> {
    let (state, events, media, crypto) = open_stores(directory, passphrase).await?;
    let strategy = recipients::strategy(&state).await;
    let config = StoreConfig::new(CrossProcessLockConfig::SingleProcess)
        .state_store(FailedLast(state))
        .event_cache_store(events)
        .media_store(media)
        .crypto_store(crypto);
    Ok((config, strategy))
}

#[cfg(not(target_family = "wasm"))]
async fn open_stores(
    directory: &Path,
    passphrase: &str,
) -> Result<
    (
        SqliteStateStore,
        SqliteEventCacheStore,
        SqliteMediaStore,
        SqliteCryptoStore,
    ),
    ClientBuildError,
> {
    let config = SqliteStoreConfig::new(directory).passphrase(Some(passphrase));
    Ok(tokio::try_join!(
        SqliteStateStore::open_with_config(&config),
        SqliteEventCacheStore::open_with_config(&config),
        SqliteMediaStore::open_with_config(&config),
        SqliteCryptoStore::open_with_config(&config),
    )?)
}

// The databases of the browser have the folder as their name.
#[cfg(target_family = "wasm")]
async fn open_stores(
    directory: &Path,
    passphrase: &str,
) -> Result<
    (
        IndexeddbStateStore,
        IndexeddbEventCacheStore,
        IndexeddbMediaStore,
        Arc<IndexeddbCryptoStore>,
    ),
    ClientBuildError,
> {
    let name = directory.to_string_lossy();
    let stores = IndexeddbStores::open(&name, Some(passphrase)).await?;
    let crypto = Arc::new(stores.crypto);
    CRYPTO_STORES.with_borrow_mut(|known| {
        known.retain(|store| store.strong_count() > 0);
        known.push(Arc::downgrade(&crypto));
    });
    Ok((stores.state, stores.event_cache, stores.media, crypto))
}

#[cfg(target_family = "wasm")]
thread_local! {
    static CRYPTO_STORES: RefCell<Vec<Weak<IndexeddbCryptoStore>>> = const {
        RefCell::new(Vec::new())
    };
}

/// A second machine on the message keys of this client.
#[cfg(target_family = "wasm")]
pub(crate) async fn crypto_machine(client: &matrix_sdk::Client) -> Option<OlmMachine> {
    let (user_id, device_id) = (client.user_id()?, client.device_id()?);
    let stores = CRYPTO_STORES.with_borrow(Clone::clone);
    for store in stores.iter().filter_map(Weak::upgrade) {
        let account = store.load_account().await.ok().flatten();
        if account.is_some_and(|own| own.user_id() == user_id && own.device_id() == device_id) {
            let machine = OlmMachineBuilder::new(user_id, device_id).with_crypto_store(store);
            return machine.build().await.ok();
        }
    }
    None
}

macro_rules! pass_on {
    ($($name:ident $(<$life:lifetime>)? ($($value:ident: $kind:ty),*) -> $answer:ty;)*) => {
        #[cfg_attr(target_family = "wasm", async_trait(?Send))]
        #[cfg_attr(not(target_family = "wasm"), async_trait)]
        impl<S: StateStore> StateStore for FailedLast<S> {
            type Error = S::Error;

            async fn load_send_queue_requests(
                &self,
                room_id: &RoomId,
            ) -> Result<Vec<QueuedRequest>, Self::Error> {
                let mut requests = self.0.load_send_queue_requests(room_id).await?;
                requests.sort_by_key(failed_for_good);
                Ok(requests)
            }

            $(async fn $name $(<$life>)? (&self, $($value: $kind),*) -> Result<$answer, Self::Error> {
                self.0.$name($($value),*).await
            })*
        }
    };
}

pass_on! {
    get_kv_data(key: StateStoreDataKey<'_>) -> Option<StateStoreDataValue>;
    set_kv_data(key: StateStoreDataKey<'_>, value: StateStoreDataValue) -> ();
    remove_kv_data(key: StateStoreDataKey<'_>) -> ();
    save_changes(changes: &StateChanges) -> ();
    get_presence_event(user_id: &UserId) -> Option<Raw<PresenceEvent>>;
    get_presence_events(user_ids: &[OwnedUserId]) -> Vec<Raw<PresenceEvent>>;
    get_state_event(room_id: &RoomId, event_type: StateEventType, state_key: &str) -> Option<RawAnySyncOrStrippedState>;
    get_state_events(room_id: &RoomId, event_type: StateEventType) -> Vec<RawAnySyncOrStrippedState>;
    get_state_events_for_keys(room_id: &RoomId, event_type: StateEventType, state_keys: &[&str]) -> Vec<RawAnySyncOrStrippedState>;
    get_profile(room_id: &RoomId, user_id: &UserId) -> Option<MinimalRoomMemberEvent>;
    get_profiles<'a>(room_id: &RoomId, user_ids: &'a [OwnedUserId]) -> BTreeMap<&'a UserId, MinimalRoomMemberEvent>;
    get_user_ids(room_id: &RoomId, memberships: RoomMemberships) -> Vec<OwnedUserId>;
    get_room_infos(room_load_settings: &RoomLoadSettings) -> Vec<RoomInfo>;
    get_users_with_display_name(room_id: &RoomId, display_name: &DisplayName) -> BTreeSet<OwnedUserId>;
    get_users_with_display_names<'a>(room_id: &RoomId, display_names: &'a [DisplayName]) -> HashMap<&'a DisplayName, BTreeSet<OwnedUserId>>;
    get_account_data_event(event_type: GlobalAccountDataEventType) -> Option<Raw<AnyGlobalAccountDataEvent>>;
    get_room_account_data_event(room_id: &RoomId, event_type: RoomAccountDataEventType) -> Option<Raw<AnyRoomAccountDataEvent>>;
    get_user_room_receipt_event(room_id: &RoomId, receipt_type: ReceiptType, receipt_thread: &ReceiptThread, user_id: &UserId) -> Option<(OwnedEventId, Receipt)>;
    get_event_room_receipt_events(room_id: &RoomId, receipt_type: ReceiptType, receipt_thread: &ReceiptThread, event_id: &EventId) -> Vec<(OwnedUserId, Receipt)>;
    get_custom_value(key: &[u8]) -> Option<Vec<u8>>;
    set_custom_value(key: &[u8], value: Vec<u8>) -> Option<Vec<u8>>;
    set_custom_value_no_read(key: &[u8], value: Vec<u8>) -> ();
    remove_custom_value(key: &[u8]) -> Option<Vec<u8>>;
    remove_room(room_id: &RoomId) -> ();
    save_send_queue_request(room_id: &RoomId, transaction_id: OwnedTransactionId, created_at: MilliSecondsSinceUnixEpoch, request: QueuedRequestKind, priority: usize) -> ();
    update_send_queue_request(room_id: &RoomId, transaction_id: &TransactionId, content: QueuedRequestKind) -> bool;
    remove_send_queue_request(room_id: &RoomId, transaction_id: &TransactionId) -> bool;
    update_send_queue_request_status(room_id: &RoomId, transaction_id: &TransactionId, error: Option<QueueWedgeError>) -> ();
    load_rooms_with_unsent_requests() -> Vec<OwnedRoomId>;
    save_dependent_queued_request(room_id: &RoomId, parent_txn_id: &TransactionId, own_txn_id: ChildTransactionId, created_at: MilliSecondsSinceUnixEpoch, content: DependentQueuedRequestKind) -> ();
    mark_dependent_queued_requests_as_ready(room_id: &RoomId, parent_txn_id: &TransactionId, sent_parent_key: SentRequestKey) -> usize;
    update_dependent_queued_request(room_id: &RoomId, own_transaction_id: &ChildTransactionId, new_content: DependentQueuedRequestKind) -> bool;
    remove_dependent_queued_request(room: &RoomId, own_txn_id: &ChildTransactionId) -> bool;
    load_dependent_queued_requests(room: &RoomId) -> Vec<DependentQueuedRequest>;
    upsert_thread_subscriptions(updates: Vec<(&RoomId, &EventId, StoredThreadSubscription)>) -> ();
    remove_thread_subscription(room: &RoomId, thread_id: &EventId) -> ();
    load_thread_subscription(room: &RoomId, thread_id: &EventId) -> Option<StoredThreadSubscription>;
    get_global_profile(user_id: &UserId) -> Option<UserProfile>;
    get_global_profiles<'a>(user_ids: &'a [OwnedUserId]) -> BTreeMap<&'a UserId, UserProfile>;
    get_missing_global_profiles<'a>(user_ids: &'a [OwnedUserId]) -> Vec<&'a UserId>;
    close() -> ();
    reopen() -> ();
    optimize() -> ();
    get_size() -> Option<usize>;
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{events::room::message::RoomMessageEventContent, room_id};
    use matrix_sdk_base::store::{MemoryStore, SerializableEventContent};

    use super::*;

    fn room() -> &'static RoomId {
        room_id!("!room:example.org")
    }

    async fn queue(failures: &[(&str, Option<QueueWedgeError>)]) -> FailedLast<MemoryStore> {
        let store = FailedLast(MemoryStore::new());
        for (id, reason) in failures {
            let id = OwnedTransactionId::from(*id);
            let content = RoomMessageEventContent::text_plain("hi").into();
            let kind = QueuedRequestKind::Event {
                content: SerializableEventContent::new(&content).unwrap(),
                extra_content: None,
                sticky_duration: None,
            };
            store
                .save_send_queue_request(
                    room(),
                    id.clone(),
                    MilliSecondsSinceUnixEpoch::now(),
                    kind,
                    0,
                )
                .await
                .unwrap();
            store
                .update_send_queue_request_status(room(), &id, reason.clone())
                .await
                .unwrap();
        }
        store
    }

    async fn order(store: &FailedLast<MemoryStore>) -> String {
        let requests = store.load_send_queue_requests(room()).await.unwrap();
        requests
            .iter()
            .map(|request| request.transaction_id.as_str())
            .collect()
    }

    fn too_large() -> Option<QueueWedgeError> {
        let msg = "too large".into();
        Some(QueueWedgeError::GenericApiError { msg })
    }

    #[tokio::test]
    async fn failed_messages_let_the_others_pass_and_keep_their_order() {
        let store = queue(&[
            ("a", too_large()),
            ("b", None),
            ("c", too_large()),
            ("d", None),
        ])
        .await;
        assert_eq!(order(&store).await, "bdac");
        let store = queue(&[("a", too_large()), ("b", too_large()), ("c", too_large())]).await;
        assert_eq!(order(&store).await, "abc");
    }

    #[tokio::test]
    async fn a_message_that_is_tried_again_passes_the_failed_ones() {
        let store = queue(&[("a", too_large()), ("b", too_large())]).await;
        store
            .update_send_queue_request_status(room(), "b".into(), None)
            .await
            .unwrap();
        assert_eq!(order(&store).await, "ba");
    }

    #[tokio::test]
    async fn messages_that_wait_for_a_new_login_keep_their_place() {
        let expired = Some(QueueWedgeError::ExpiredAccessToken);
        let store = queue(&[("a", too_large()), ("b", expired), ("c", None)]).await;
        assert_eq!(order(&store).await, "bca");
    }
}
