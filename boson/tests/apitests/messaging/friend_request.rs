// Copyright (c) 2023 -      bosonnetwork.io
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

use std::time::{Duration, SystemTime};

use serial_test::serial;
use tokio::{sync::mpsc, time};

use boson::{
    Id,
    messaging::{
        Client,
        ContactType,
        FriendRequest,
        FriendRequestListener,
        Options,
        OptionsBuilder,
    },
};
use crate::testenv;

const BOB_YAML: &str = "tests/apitests/messaging/bob.yaml";
const ALICE_YAML: &str = "tests/apitests/messaging/alice.yaml";

fn load_options(path: impl AsRef<std::path::Path>) -> Options {
    testenv::init();
    Options::load(path).unwrap()
}

fn options_builder_from(options: &Options) -> OptionsBuilder {
    let mut builder = Options::builder();
    builder.with_peer_id(*options.peer_id());
    builder
        .with_peer_endpoint(options.peer_endpoint().as_str())
        .unwrap();
    builder.with_user_keypair(options.user_key().clone());
    builder.with_device_keypair(options.device_key().clone());
    builder.with_data_dir(options.data_dir());
    builder
        .with_database(options.database_uri(), options.database_pool_size())
        .unwrap();
    builder.with_database_schema(options.database_schema());
    builder.with_log_level(options.log_level());
    builder.with_log_console(options.log_console());
    if let Some(log_file) = options.log_file() {
        builder.with_log_file(log_file);
    }
    builder
}

#[derive(Debug)]
enum FriendRequestEvent {
    Request { user_id: Id, hello: Option<String> },
    Accepted { user_id: Id },
}

struct FriendRequestCapture {
    events: mpsc::UnboundedSender<FriendRequestEvent>,
}

impl FriendRequestListener for FriendRequestCapture {
    fn on_friend_request(&self, user_id: &Id, hello: Option<&str>) {
        self.events
            .send(FriendRequestEvent::Request {
                user_id: *user_id,
                hello: hello.map(ToOwned::to_owned),
            })
            .expect("Friend request test receiver should remain open");
    }

    fn on_friend_request_accepted(&self, user_id: &Id) {
        self.events
            .send(FriendRequestEvent::Accepted { user_id: *user_id })
            .expect("Friend request test receiver should remain open");
    }
}

fn create_client_with_friend_request_capture(
    config: &str,
) -> (Client, mpsc::UnboundedReceiver<FriendRequestEvent>) {
    let options = load_options(config);
    let (events, receiver) = mpsc::unbounded_channel();
    let mut builder = options_builder_from(&options);
    builder.with_friend_request_listener(FriendRequestCapture { events });
    (Client::new(builder.build().unwrap()), receiver)
}

async fn wait_until_ready(client: &Client) {
    time::timeout(Duration::from_secs(30), async {
        while !client.is_connected() || !client.is_ready() {
            time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("Client should connect and subscribe within 30 seconds");
}

async fn start_clients(first: &Client, second: &Client) {
    assert_ne!(first.user_id(), second.user_id());
    let (first_start, second_start) = tokio::join!(first.start(), second.start());
    assert!(first_start.is_ok());
    assert!(second_start.is_ok());

    tokio::join!(wait_until_ready(first), wait_until_ready(second));
}

async fn stop_clients(first: &Client, second: &Client) {
    let (first_stop, second_stop) = tokio::join!(first.stop(), second.stop());
    assert!(first_stop.is_ok());
    assert!(second_stop.is_ok());
    assert!(!first.is_running());
    assert!(!first.is_connected());
    assert!(!first.is_ready());
    assert!(!second.is_running());
    assert!(!second.is_connected());
    assert!(!second.is_ready());
}

async fn clear_friend_requests(first: &Client, second: &Client) {
    let (first_clear, second_clear) = tokio::join!(
        first.clear_friend_requests(),
        second.clear_friend_requests()
    );
    assert!(first_clear.is_ok());
    assert!(second_clear.is_ok());
}

async fn clear_conversations(client: &Client) {
    let conversations = client.conversations().await.unwrap_or_default();
    for conversation in conversations {
        assert!(client.remove_conversation(conversation.id()).await.is_ok());
    }
}

async fn reset_clients(first: &Client, second: &Client) {
    clear_conversations(first).await;
    clear_conversations(second).await;
    clear_friend_requests(first, second).await;

    let (first_clear, second_clear) = tokio::join!(first.clear_contacts(), second.clear_contacts());
    assert!(first_clear.is_ok());
    assert!(second_clear.is_ok());
}

async fn wait_for_friend_request(
    client: &Client,
    user_id: Id,
    created_at: SystemTime,
    accepted: bool,
) -> FriendRequest {
    time::timeout(Duration::from_secs(15), async {
        loop {
            if let Some(request) = client.get_friend_request(user_id).await.unwrap() {
                if request.created() == created_at && request.is_accepted() == accepted {
                    return request;
                }
            }
            time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("The matching friend request should arrive within 15 seconds")
}

async fn wait_for_any_friend_request(
    client: &Client,
    user_id: Id,
    accepted: bool,
) -> FriendRequest {
    time::timeout(Duration::from_secs(15), async {
        loop {
            if let Some(request) = client.get_friend_request(user_id).await.unwrap() {
                if request.is_accepted() == accepted {
                    return request;
                }
            }
            time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("The friend request should arrive within 15 seconds")
}

async fn next_friend_request_event(
    receiver: &mut mpsc::UnboundedReceiver<FriendRequestEvent>,
) -> FriendRequestEvent {
    time::timeout(Duration::from_secs(15), receiver.recv())
        .await
        .expect("The friend request listener should fire within 15 seconds")
        .expect("The friend request listener should remain open")
}

async fn assert_no_friend_request_event(
    receiver: &mut mpsc::UnboundedReceiver<FriendRequestEvent>,
    duration: Duration,
) {
    assert!(
        time::timeout(duration, receiver.recv()).await.is_err(),
        "No extra friend request listener event was expected"
    );
}

fn assert_pending_request(
    request: &FriendRequest,
    user_id: Id,
    initiator_id: Id,
    hello: Option<&str>,
    outgoing: bool,
) {
    assert_eq!(request.user_id(), &user_id);
    assert_eq!(request.initiator_id(), &initiator_id);
    assert_eq!(request.hello(), hello);
    assert_eq!(request.is_outgoing(), outgoing);
    assert!(!request.is_accepted());
    assert!(request.accepted().is_none());
    assert!(request.created() <= request.updated());
    assert!(!request.is_expired());
}

fn assert_accepted_request(request: &FriendRequest) {
    assert!(request.is_accepted());
    let accepted = request
        .accepted()
        .expect("An accepted request should expose its acceptance time");
    assert!(accepted >= request.created());
    assert!(request.updated() >= accepted);
    assert!(!request.is_expired());
}

async fn wait_for_friend_contact(client: &Client, user_id: &Id) {
    time::timeout(Duration::from_secs(15), async {
        loop {
            if client
                .contact(user_id)
                .await
                .unwrap()
                .is_some_and(|contact| contact.contact_type() == ContactType::Friend)
            {
                return;
            }
            time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("The friend contact should be created within 15 seconds");
}

async fn remove_contact_if_present(client: &Client, user_id: &Id) {
    if client.contact(user_id).await.unwrap().is_some() {
        assert!(client.remove_contact(user_id).await.is_ok());
    }
}

async fn cleanup(
    sender: &Client,
    recipient: &Client,
    sender_id: Id,
    recipient_id: Id,
) {
    clear_friend_requests(sender, recipient).await;
    tokio::join!(
        remove_contact_if_present(sender, &recipient_id),
        remove_contact_if_present(recipient, &sender_id),
    );
    stop_clients(sender, recipient).await;
}

#[tokio::test]
#[serial]
async fn test_sent_request_before_acceptance() {
    let (sender, _sender_events) = create_client_with_friend_request_capture(BOB_YAML);
    let (recipient, mut recipient_events) =
        create_client_with_friend_request_capture(ALICE_YAML);
    let sender_id = *sender.user_id();
    let recipient_id = *recipient.user_id();

    start_clients(&sender, &recipient).await;
    reset_clients(&sender, &recipient).await;

    assert!(sender.friend_request(recipient_id, Some("hello")).await.is_ok());

    let outgoing = wait_for_any_friend_request(&sender, recipient_id, false)
        .await;
    assert_pending_request(&outgoing, recipient_id, sender_id, Some("hello"), true);
    assert_eq!(sender.get_friend_requests().await.unwrap().len(), 1);

    let incoming = wait_for_friend_request(
        &recipient,
        sender_id,
        outgoing.created(),
        false,
    )
    .await;
    assert_pending_request(&incoming, sender_id, sender_id, Some("hello"), false);
    assert_eq!(recipient.get_friend_requests().await.unwrap().len(), 1);

    match next_friend_request_event(&mut recipient_events).await {
        FriendRequestEvent::Request { user_id, hello } => {
            assert_eq!(user_id, sender_id);
            assert_eq!(hello.as_deref(), Some("hello"));
        }
        event => panic!("Expected an incoming request listener event, got {event:?}"),
    }
    assert_no_friend_request_event(&mut recipient_events, Duration::from_millis(250)).await;

    cleanup(&sender, &recipient, sender_id, recipient_id).await;
}

#[tokio::test]
#[serial]
async fn test_sent_request_after_acceptance() {
    let (sender, mut sender_events) = create_client_with_friend_request_capture(BOB_YAML);
    let (recipient, mut recipient_events) =
        create_client_with_friend_request_capture(ALICE_YAML);
    let sender_id = *sender.user_id();
    let recipient_id = *recipient.user_id();

    start_clients(&sender, &recipient).await;
    reset_clients(&sender, &recipient).await;

    assert!(sender.friend_request(recipient_id, Some("hello")).await.is_ok());

    let outgoing = wait_for_any_friend_request(&sender, recipient_id, false)
        .await;
    let incoming = wait_for_friend_request(
        &recipient,
        sender_id,
        outgoing.created(),
        false,
    )
    .await;
    assert_pending_request(&incoming, sender_id, sender_id, Some("hello"), false);

    assert!(recipient.accept_friend_request(sender_id).await.is_ok());

    let accepted = wait_for_friend_request(
        &sender,
        recipient_id,
        outgoing.created(),
        true,
    )
    .await;
    assert_accepted_request(&accepted);
    assert_eq!(accepted.user_id(), &recipient_id);
    assert_eq!(accepted.initiator_id(), &sender_id);

    match next_friend_request_event(&mut sender_events).await {
        FriendRequestEvent::Accepted { user_id } => assert_eq!(user_id, recipient_id),
        event => panic!("Expected an accepted listener event, got {event:?}"),
    }

    match next_friend_request_event(&mut recipient_events).await {
        FriendRequestEvent::Request { user_id, hello } => {
            assert_eq!(user_id, sender_id);
            assert_eq!(hello.as_deref(), Some("hello"));
        }
        event => panic!("Expected an incoming request listener event, got {event:?}"),
    }
    assert_no_friend_request_event(&mut recipient_events, Duration::from_millis(250)).await;

    cleanup(&sender, &recipient, sender_id, recipient_id).await;
}

#[tokio::test]
#[serial]
async fn test_received_request_before_acceptance() {
    let (sender, _sender_events) = create_client_with_friend_request_capture(BOB_YAML);
    let (recipient, mut recipient_events) =
        create_client_with_friend_request_capture(ALICE_YAML);
    let sender_id = *sender.user_id();
    let recipient_id = *recipient.user_id();

    start_clients(&sender, &recipient).await;
    reset_clients(&sender, &recipient).await;

    // Nothing exists to accept yet.
    assert!(recipient.accept_friend_request(sender_id).await.is_err());
    assert!(sender.friend_request(recipient_id, Some("hello")).await.is_ok());

    let outgoing = wait_for_any_friend_request(&sender, recipient_id, false)
        .await;
    let incoming = wait_for_friend_request(
        &recipient,
        sender_id,
        outgoing.created(),
        false,
    )
    .await;
    assert_pending_request(&incoming, sender_id, sender_id, Some("hello"), false);

    // Only the recipient may accept the pending request.
    assert!(sender.accept_friend_request(recipient_id).await.is_err());
    assert!(!incoming.is_accepted());
    assert!(incoming.accepted().is_none());

    match next_friend_request_event(&mut recipient_events).await {
        FriendRequestEvent::Request { user_id, hello } => {
            assert_eq!(user_id, sender_id);
            assert_eq!(hello.as_deref(), Some("hello"));
        }
        event => panic!("Expected an incoming request listener event, got {event:?}"),
    }
    assert_no_friend_request_event(&mut recipient_events, Duration::from_millis(250)).await;

    cleanup(&sender, &recipient, sender_id, recipient_id).await;
}

#[tokio::test]
#[serial]
async fn test_received_request_after_acceptance() {
    let (sender, mut sender_events) = create_client_with_friend_request_capture(BOB_YAML);
    let (recipient, mut recipient_events) =
        create_client_with_friend_request_capture(ALICE_YAML);
    let sender_id = *sender.user_id();
    let recipient_id = *recipient.user_id();

    start_clients(&sender, &recipient).await;
    reset_clients(&sender, &recipient).await;

    assert!(sender.friend_request(recipient_id, Some("hello")).await.is_ok());

    let outgoing = wait_for_any_friend_request(&sender, recipient_id, false)
        .await;
    let _incoming = wait_for_friend_request(
        &recipient,
        sender_id,
        outgoing.created(),
        false,
    )
    .await;

    match next_friend_request_event(&mut recipient_events).await {
        FriendRequestEvent::Request { user_id, hello } => {
            assert_eq!(user_id, sender_id);
            assert_eq!(hello.as_deref(), Some("hello"));
        }
        event => panic!("Expected an incoming request listener event, got {event:?}"),
    }

    assert!(recipient.accept_friend_request(sender_id).await.is_ok());

    let local = wait_for_friend_request(&recipient, sender_id, outgoing.created(), true).await;
    assert_accepted_request(&local);
    assert_eq!(local.user_id(), &sender_id);
    assert_eq!(local.initiator_id(), &sender_id);

    let accepted = wait_for_friend_request(
        &sender,
        recipient_id,
        outgoing.created(),
        true,
    )
    .await;
    assert_accepted_request(&accepted);

    let accepted_at = accepted.accepted().unwrap();
    let local_accepted_at = local.accepted().unwrap();
    let diff = accepted_at
        .duration_since(local_accepted_at)
        .or_else(|_| local_accepted_at.duration_since(accepted_at))
        .unwrap();
    assert!(diff <= Duration::from_secs(1));

    match next_friend_request_event(&mut sender_events).await {
        FriendRequestEvent::Accepted { user_id } => assert_eq!(user_id, recipient_id),
        event => panic!("Expected an accepted listener event, got {event:?}"),
    }
    assert_no_friend_request_event(&mut recipient_events, Duration::from_millis(250)).await;

    wait_for_friend_contact(&sender, &recipient_id).await;
    wait_for_friend_contact(&recipient, &sender_id).await;

    cleanup(&sender, &recipient, sender_id, recipient_id).await;
}
