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

use std::fmt;
use serde::{Serialize, Deserialize};

use boson_api::Id;
use crate::channel::Role;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChannelMembersRole {
    #[serde(rename = "ids")]
    member_ids: Vec<Id>,

    #[serde(rename = "r")]
    role: i32,
}

impl ChannelMembersRole {
    pub(crate) fn new(member_ids: Vec<Id>, role: Role) -> Self {
        Self {
            member_ids,
            role: role as i32
        }
    }

    pub(crate) fn member_ids(&self) -> &[Id] {
        &self.member_ids
    }

    pub(crate) fn role(&self) -> Role {
        Role::from_i32(self.role)
    }

    pub(crate) fn ids_take(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.member_ids)
    }
}

impl fmt::Display for ChannelMembersRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f,"ChannelMembersRole={{ member_ids: {:?}, role: {:?} }}",
            self.member_ids,
            self.role
        )
    }
}

#[cfg(test)]
#[path = "../../unitests/test_channel_members_role.rs"]
mod test_channel_members_role;
