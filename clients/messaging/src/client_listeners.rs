use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use boson_api::Id;
use crate::{
    connection_listener::ConnectionListener,
    message_listener::MessageListener,
    channel_listener::ChannelListener,
    contact_listener::ContactListener,
    session_listener::SessionListener,
    friend_request::FriendRequestListener,
    message::Message,
    channel::Channel,
    channel::ChannelMember,
    contact::Contact,
    SessionInfo
};
use crate::internal::{
    PhotonMessage,
    PhotonChannel,
    PhotonContact,
};

pub(crate) struct ClientListeners {
    connection: Arc<dyn ConnectionListener>,
    pub(crate) message: Arc<dyn MessageListener>,
    channel: Arc<dyn ChannelListener>,
    contact: Arc<dyn ContactListener>,
    session: Arc<dyn SessionListener>,
    friend_request: Arc<dyn FriendRequestListener>,
    connected: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
}

fn dispatch<L, F>(listener: Arc<L>, callback: F)
where
    L: ?Sized + Send + Sync + 'static,
    F: FnOnce(&L) + Send + 'static,
{
    tokio::task::spawn(async move {
        callback(listener.as_ref());
    });
}

impl ClientListeners {
    pub(crate) fn new(
        connection: Arc<dyn ConnectionListener>,
        message: Arc<dyn MessageListener>,
        channel: Arc<dyn ChannelListener>,
        contact: Arc<dyn ContactListener>,
        session: Arc<dyn SessionListener>,
        friend_request: Arc<dyn FriendRequestListener>,
        connected: Arc<AtomicBool>,
        ready: Arc<AtomicBool>,
    ) -> Self {
        Self {
            connection,
            message,
            channel,
            contact,
            session,
            friend_request,
            connected,
            ready,
        }
    }
    pub(crate) fn on_connecting(&self) {
        self.ready.store(false, Ordering::Release);
        dispatch(
            self.connection.clone(),
            |l| l.on_connecting()
        );
    }

    pub(crate) fn on_connected(&self) {
        self.connected.store(true, Ordering::Release);
        dispatch(
            self.connection.clone(),
            |l| l.on_connected()
        );
    }

    pub(crate) fn on_ready(&self) {
        self.ready.store(true, Ordering::Release);
        dispatch(
            self.connection.clone(),
            |l| l.on_ready()
        );
    }

    pub(crate) fn on_disconnected(&self) {
        self.connected.store(false, Ordering::Release);
        self.ready.store(false, Ordering::Release);
        dispatch(
            self.connection.clone(),
            |l| l.on_disconnected()
        );
    }

    pub(crate) fn on_message(&self, message: PhotonMessage) {
        let message: Message = message.into();
        dispatch(
            self.message.clone(),
            move |l| l.on_message(&message)
        );
    }

    pub(crate) fn on_sent(&self, message: PhotonMessage) {
        let message: Message = message.into();
        dispatch(
            self.message.clone(),
            move |l| l.on_sent(&message)
        );
    }

    pub(crate) fn on_channel_created(&self, channel: PhotonChannel) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_channel_created(&channel)
        );
    }

    pub(crate) fn on_channel_deleted(&self, channel: PhotonChannel) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_channel_deleted(&channel)
        );
    }

    pub(crate) fn on_joined_channel(&self, channel: PhotonChannel) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_joined_channel(&channel)
        );
    }

    pub(crate) fn on_left_channel(&self, channel: PhotonChannel) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_left_channel(&channel)
        );
    }

    pub(crate) fn on_channel_ownership_transferred(&self, channel: PhotonChannel, old_owner: Id, new_owner: Id) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| {
                l.on_channel_ownership_transferred(&channel, &old_owner, &new_owner)
            }
        );
    }

    pub(crate) fn on_channel_session_key_rotated(&self, channel: PhotonChannel) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_channel_session_key_rotated(&channel)
        );
    }

    pub(crate) fn on_channel_updated(&self, channel: PhotonChannel) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_channel_updated(&channel)
        );
    }

    pub(crate) fn on_channel_member_joined(&self, channel: PhotonChannel, member: ChannelMember) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_channel_member_joined(&channel, &member)
        );
    }

    pub(crate) fn on_channel_member_left(&self, channel: PhotonChannel, member: ChannelMember) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| l.on_channel_member_left(&channel, &member)
        );
    }

    pub(crate) fn on_channel_members_removed(&self, channel: PhotonChannel, members: Vec<ChannelMember>) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| {
                l.on_channel_members_removed(&channel, &members)
            }
        );
    }

    pub(crate) fn on_channel_members_banned(&self, channel: PhotonChannel, members: Vec<ChannelMember>) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| {
                l.on_channel_members_banned(&channel, &members)
            }
        );
    }

    pub(crate) fn on_channel_members_unbanned(&self, channel: PhotonChannel, members: Vec<ChannelMember>) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| {
                l.on_channel_members_unbanned(&channel, &members)
            }
        );
    }

    pub(crate) fn on_channel_members_role_changed(&self, channel: PhotonChannel, members: Vec<ChannelMember>) {
        let channel: Channel = channel.into();
        dispatch(
            self.channel.clone(),
            move |l| {
                l.on_channel_members_role_changed(&channel, &members)
            }
        );
    }

    pub(crate) fn on_contact_added(&self, contact: PhotonContact) {
        let contact: Contact = contact.into();
        dispatch(
            self.contact.clone(),
            move |l| l.on_contact_added(&contact)
        );
    }

    pub(crate) fn on_contacts_updated(&self, contacts: Vec<PhotonContact>) {
        let contacts = contacts
            .into_iter()
            .map(|contact| contact.into())
            .collect::<Vec<_>>();
        dispatch(
            self.contact.clone(),
            move |l| l.on_contacts_updated(&contacts)
        );
    }

    pub(crate) fn on_contacts_removed(&self, contact_ids: Vec<Id>) {
        dispatch(
            self.contact.clone(),
            move |l| l.on_contacts_removed(contact_ids.as_slice())
        );
    }

    pub(crate) fn on_contacts_cleared(&self) {
        dispatch(
            self.contact.clone(),
            |l| l.on_contacts_cleared()
        );
    }

    pub(crate) fn on_new_session(&self, session: SessionInfo) {
        dispatch(
            self.session.clone(),
            move |l| l.on_new_session(&session)
        );
    }

    pub(crate) fn on_friend_request(&self, user_id: Id, hello: Option<String>) {
        dispatch(
            self.friend_request.clone(),
            move |l| {
                l.on_friend_request(&user_id, hello.as_deref())
            }
        );
    }

    pub(crate) fn on_friend_request_accepted(&self, user_id: Id) {
        dispatch(
            self.friend_request.clone(),
            move |l| {
                l.on_friend_request_accepted(&user_id)
            }
        );
    }
}