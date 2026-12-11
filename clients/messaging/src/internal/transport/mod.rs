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

use std::{
    cell::RefCell,
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::atomic::Ordering,
    time::{Duration, SystemTime},
};
use futures::{
    stream::FuturesUnordered,
    FutureExt,
};
use log::warn;

use boson_api::{
    Result,
    errors::StateError,
    Id,
    Identity,
};

use crate::{
    ContactHandler,
};
use crate::internal::{
    PhotonChannel,
    PhotonContact,
    PhotonConversation,
    PhotonFriendRequest,
};

pub(super) const MESSAGE_VERSION: u8 = 2;

pub(super) const RPC_TIMEOUT: Duration = Duration::from_secs(15);

impl RpcServer {
    fn origin_timestamp(&self) -> i64 {
        let now = boson_api::as_ms!(SystemTime::now()) as i64;
        let mut prev = self.origin_timestamp.load(Ordering::SeqCst);
        loop {
            let next = now.max(prev.saturating_add(1));
            match self.origin_timestamp.compare_exchange_weak(
                prev,
                next,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return next,
                Err(actual) => prev = actual,
            }
        }
    }

    /// Queues a contact resync if one is due and none is already running.
    pub(crate) fn schedule_contact_sync(
        self: &Rc<Self>,
        pending: &mut FuturesUnordered<Pin<Box<dyn Future<Output = ()>>>>,
    ) {
        if self.is_running()
            && self.is_ready()
            && !self.sync_running.get()
            && self.contact_sync_needed.replace(false)
        {
            self.sync_running.set(true);
            let session = self.clone();
            pending.push(
                async move {
                    if let Err(error) = session.sync_contacts().await {
                        warn!("Contact resynchronization failed: {error}");
                    }
                    session.sync_running.set(false);
                }
                .boxed_local(),
            );
        }
    }

    fn close_transport(&self) {
        self.running.set(false);
        self.pending_calls.clear("TODO");
        self.close();
        self.reconnect_at.set(None);
        self.ready.set(false);
        if self.connected.replace(false) {
            self.listeners.on_disconnected();
        }
    }

    pub(crate) fn user_id(&self) -> &Id {
        self.user_identity.id()
    }

    pub(crate) fn device_id(&self) -> &Id {
        self.device_identity.id()
    }

    pub(crate) fn peer_id(&self) -> &Id {
        self.options.peer_id()
    }

    fn advance_contacts_revision(&self, revision: i32) {
        self.contacts_revision.set(revision);
    }

    pub(crate) async fn put_contact(&self, contact: &PhotonContact) -> Result<()> {
        let revision = self.contacts_revision.get();
        self.repository
            .borrow_mut()
            .put_contact(revision, contact, contact.session_key())?;
        self.invalidate_conversation_context(contact.id());
        Ok(())
    }

    pub(crate) fn get_channel(&self, id: &Id) -> Option<PhotonChannel> {
        self.repository.borrow_mut().load_channel(id).ok().flatten()
    }

    pub(crate) fn put_channel(&self, channel: &PhotonChannel) -> Result<()> {
        let revision = self.contacts_revision.get();
        self.repository.borrow_mut().put_channel(revision, channel)?;
        self.invalidate_conversation_context(channel.id());
        Ok(())
    }

    pub(crate) async fn remove_channel(&self, channel_id: &Id) {
        if let Err(error) = self.repository.borrow_mut().remove_channel_locally(channel_id) {
            warn!("Failed to remove channel {channel_id}: {error}");
        }
        self.repository.borrow_mut().remove_conversation_cache(channel_id);
    }

    pub(crate) async fn remove_contact(&self, contact_id: &Id) {
        let revision = self.contacts_revision.get();
        if let Err(error) = self.repository
            .borrow_mut()
            .remove_contact(revision, contact_id)
        {
            warn!("Failed to remove contact {contact_id}: {error}");
        }
        self.repository.borrow_mut().remove_channel_locally(contact_id).ok();
        self.repository.borrow_mut().remove_conversation_cache(contact_id);
        self.blocked_contacts.lock().unwrap().remove(contact_id);
    }

    pub(crate) async fn remove_channels(&self) {
        let ids = self.repository.borrow_mut().stored_channels()
            .unwrap_or_default()
            .into_iter()
            .map(|channel| channel.id)
            .collect::<Vec<_>>();
        if let Err(error) = self.repository.borrow_mut().remove_channels(self.contacts_revision.get()) {
            warn!("Failed to remove channels: {error}");
        }
        for id in ids {
            self.repository.borrow_mut().remove_conversation_cache(&id);
        }
    }

    pub(crate) async fn conversation_or_create(&self, id: &Id) -> Result<Rc<RefCell<PhotonConversation>>> {
        if let Ok(Some(conversation)) = self.repository.borrow_mut().load_conversation(id) {
            return Ok(conversation);
        };

        let contact = self
            .get_contact(id)
            .await
            .ok_or_else(|| StateError::new(format!("No contact found for {id}")))?;
        let conversation = Rc::new(RefCell::new(
            PhotonConversation::new(contact)
        ));
        self.repository
            .borrow_mut()
            .cache_conversation(conversation.clone());

        Ok(conversation)
    }

    pub(crate) fn ensure_session_context<'a>(
        &self,
        conversation: &'a mut PhotonConversation,
    ) -> Result<&'a mut crate::internal::SessionContext> {
        conversation.ensure_session_context(&self.session_context_factory)
    }

    pub(crate) fn invalidate_conversation_context(&self, id: &Id) {
        self.repository.borrow_mut().remove_conversation_cache(id);
    }

    pub(crate) fn put_conversation(&self, conversation: PhotonConversation) -> Result<()> {
        self.repository.borrow_mut().put_conversation(conversation)
    }

    pub(crate) fn put_friend_request(&self, request: &PhotonFriendRequest) -> Result<()> {
        self.repository
            .borrow_mut()
            .put_friend_request(request)
    }
}

mod rpc_server;
mod transport;
mod dispatch;
mod inbound;
mod outbound;
mod mqtt;
pub(crate) use rpc_server::RpcServer;

