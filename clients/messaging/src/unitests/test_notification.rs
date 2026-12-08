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

use boson_api::Id;
use crate::{
    channel::{Permission, Role},
    SessionInfo,
};
use crate::internal::{
    notification::{Body, Notification},
    ChannelInfo,
    ChannelInfoUpdate,
    ChannelMembersRole,
    ContactMutation,
    ContactSync,
    OpaqueContact,
    PhotonChannelMember,
};

#[test]
fn test_notification() {
    let id = Id::random();
    let other = Id::random();
    let session = Id::random();

    let bodies = vec![
        Body::SessionNew(SessionInfo::new(other, true, 7, None)),
        Body::ContactSync(
            ContactSync::up_to_date(3).expect("valid up-to-date contact sync"),
        ),
        Body::ContactSync(
            ContactSync::delta(3, vec![ContactMutation::clear(2)])
                .expect("valid delta contact sync"),
        ),
        Body::ContactSync(
            ContactSync::snapshot(3, vec![OpaqueContact::new(other, 2, vec![1, 2, 3])])
                .expect("valid snapshot contact sync"),
        ),
        Body::ChannelCreate(ChannelInfo::new(
            other,
            id,
            session,
            Some(vec![1, 2, 3]),
            Permission::Public,
            None,
            None,
            false,
            0,
            0,
            Vec::new(),
        )),
        Body::ChannelDeletion,
        Body::ChannelJoin(ChannelInfo::new(
            other,
            id,
            session,
            Some(vec![1, 2, 3]),
            Permission::Public,
            None,
            None,
            false,
            0,
            0,
            Vec::new(),
        )),
        Body::ChannelLeave,
        Body::ChannelOwnershipTransfer(other),
        Body::ChannelSessionKeyRotate(vec![7; 64]),
        Body::ChannelInfoUpdate(ChannelInfoUpdate::new()),
        Body::ChannelMembersRoleUpdate(ChannelMembersRole::new(vec![other], Role::Member)),
        Body::ChannelMembersBan(vec![other]),
        Body::ChannelMembersUnban(vec![other]),
        Body::ChannelMembersRemove(vec![other]),
        Body::ChannelMemberJoin(PhotonChannelMember::new(other, Role::Member, 1)),
        Body::ChannelMemberLeave(other),
    ];

    for body in bodies {
        let expected = format!("{:?}", body);
        let notification = Notification::new(id, id, 42, body);

        let encoded = serde_cbor::to_vec(notification.body())
            .expect("notification body should serialize");
        let decoded: Body = serde_cbor::from_slice(&encoded)
            .expect("notification body should deserialize");

        assert_eq!(format!("{:?}", decoded), expected);
    }
}
