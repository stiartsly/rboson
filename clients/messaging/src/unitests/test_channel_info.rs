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

use std::collections::BTreeMap;
use serde_cbor::{
    value::from_value,
    Value
};

use boson_api::Id;
use crate::{
    channel::{Permission, Role},
    internal::{ChannelInfo, PhotonChannelMember},
};

#[test]
fn test_serde() {
    let channel_id  = Id::random();
    let owner_id    = Id::random();
    let session_id  = Id::random();
    let member = PhotonChannelMember::new(owner_id, Role::Owner, 123);
    let origin = ChannelInfo::new(
        channel_id,
        owner_id,
        session_id,
        Some(vec![1, 2, 3]),
        Permission::MemberInvite,
        Some("channel name".to_string()),
        Some("channel notice".to_string()),
        true,
        100,
        200,
        vec![member],
    );

    assert_eq!(origin.channel_id(), &channel_id);
    assert_eq!(origin.owner_id(), &owner_id);
    assert_eq!(origin.session_id(), &session_id);
    assert_eq!(origin.session_key(), Some(&[1, 2, 3][..]));
    assert_eq!(origin.permission(), Permission::MemberInvite);
    assert_eq!(origin.name(), Some("channel name"));
    assert_eq!(origin.notice(), Some("channel notice"));
    assert!(origin.announce());
    assert_eq!(origin.created_at(), 100);
    assert_eq!(origin.updated_at(), 200);
    assert_eq!(origin.members().len(), 1);

    let encoded = serde_cbor::to_vec(&origin).unwrap();
    let decoded: ChannelInfo = serde_cbor::from_slice(&encoded).unwrap();
    assert_eq!(decoded, origin);
}

#[test]
fn test_serde_missing_fields() {
    let channel_id = Id::random();
    let owner_id = Id::random();
    let session_id = Id::random();
    let map = [
        (Value::Text("id".into()),  Value::Bytes(channel_id.as_bytes().to_vec())),
        (Value::Text("o".into()),   Value::Bytes(owner_id.as_bytes().to_vec())),
        (Value::Text("sid".into()), Value::Bytes(session_id.as_bytes().to_vec())),
        (Value::Text("p".into()),   Value::Integer(0)),
    ].into_iter().collect::<BTreeMap<_, _>>();

    for field in ["id", "o", "sid", "p"] {
        let mut updated = map.clone();
        updated.remove(&Value::Text(field.into()));

        let rc = from_value::<ChannelInfo>(Value::Map(updated));
        assert!(rc.is_err(), "{field}");
    }

    for permission in [-1, 4] {
        let mut updated = map.clone();
        updated.insert(Value::Text("p".into()), Value::Integer(permission));

        let info = from_value::<ChannelInfo>(Value::Map(updated));
        assert!(info.is_err());
    }
}
