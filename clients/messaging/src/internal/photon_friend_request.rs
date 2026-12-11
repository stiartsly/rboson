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
    any::Any,
    time::{Duration, SystemTime}
};

use boson_api::Id;
use crate::{
    FriendRequest,
    FriendRequestHandler,
};

const EXPIRATION: i64 = Duration::from_secs(60 * 60 * 24 * 7).as_millis() as i64; // 1 week

#[derive(Debug, Clone)]
pub(crate) struct PhotonFriendRequest {
    user_id     : Id,
    initiator_id: Id,
    hello       : Option<String>,
    accepted    : bool,

    created_at  : i64,
    accepted_at : Option<i64>,
    updated_at  : i64,
}

impl PhotonFriendRequest {
    pub(crate) fn new(
        user_id: Id,
        initiator_id: Id,
        hello: Option<&str>,
        created_at: i64,
        updated_at: Option<i64>,
    ) -> Self {
        let updated_at = updated_at.unwrap_or(created_at);
        let created_at = not_in_the_future(created_at, updated_at);
        Self {
            user_id,
            initiator_id,
            hello: hello.map(Into::into),
            accepted: false,
            created_at,
            accepted_at: None,
            updated_at,
        }
    }

    pub(crate) fn from_record(
        user_id: Id,
        initiator_id: Id,
        hello: Option<String>,
        accepted: bool,
        created_at: i64,
        accepted_at: Option<i64>,
        updated_at: i64,
    ) -> Self {
        let updated_at = if updated_at != 0 { updated_at } else { created_at };
        let created_at = not_in_the_future(created_at, updated_at);
        Self {
            user_id,
            initiator_id,
            hello,
            accepted,
            created_at,
            accepted_at,
            updated_at,
        }
    }

    pub(crate) fn accept_now(&mut self) {
        let now = boson_api::as_ms!(SystemTime::now()) as i64;
        self.accept(now);
    }

    pub(crate) fn accept(&mut self, timestamp: i64) {
        self.accepted = true;
        self.accepted_at = Some(timestamp);
        self.updated_at = timestamp;
    }

    pub(crate) fn is_expired_on_accept(&self, timestamp: i64) -> bool {
        let now = boson_api::as_ms!(SystemTime::now()) as i64;
        self.is_expired_ms(not_in_the_future(
            timestamp,
            now,
        ))
    }

    pub(crate) fn is_expired_ms(&self, timestamp: i64) -> bool {
        if self.accepted {
            return false;
        }
        timestamp.saturating_sub(self.created_at) >= EXPIRATION
    }

    pub(crate) fn created_ms(&self) -> i64 {
        self.created_at
    }

    pub(crate) fn accepted_ms(&self) -> Option<i64> {
        self.accepted_at.map(|v| v)
    }

    pub(crate) fn updated_ms(&self) -> i64 {
        self.updated_at
    }
}

impl FriendRequestHandler for PhotonFriendRequest {
    fn user_id(&self) -> &Id {
        &self.user_id
    }

    fn initiator_id(&self) -> &Id {
        &self.initiator_id
    }

    fn hello(&self) -> Option<&str> {
        self.hello.as_deref()
    }

    fn is_outgoing(&self) -> bool {
        self.initiator_id() != self.user_id()
    }

    fn is_accepted(&self) -> bool {
        self.accepted
    }

    fn is_expired(&self) -> bool {
        self.is_expired_ms(boson_api::as_ms!(SystemTime::now()) as i64)
    }

    fn created(&self) -> SystemTime {
        boson_api::from_ms!(self.created_at as u64)
    }

    fn accepted(&self) -> Option<SystemTime> {
        self.accepted_at.map(|value| boson_api::from_ms!(value as u64))
    }

    fn updated(&self) -> SystemTime {
        boson_api::from_ms!(self.updated_at as u64)
    }
}

impl Into<FriendRequest> for PhotonFriendRequest {
    fn into(self) -> FriendRequest {
        Box::new(self)
    }
}

impl From<FriendRequest> for PhotonFriendRequest {
    fn from(value: FriendRequest) -> Self {
        let value: Box<dyn Any> = value;
        *value
            .downcast::<Self>()
            .expect("not a PhotonFriendRequest object")
    }
}

fn not_in_the_future(time: i64, now: i64) -> i64 {
    time.min(now)
}
