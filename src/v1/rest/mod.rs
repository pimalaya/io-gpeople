//! # People API v1 resources
//!
//! People API v1 resources: each method is a file and each resource a
//! module, mirroring the reference tree.
//!
//! <https://developers.google.com/people/api/rest>

#[cfg(feature = "client")]
use serde::{Deserialize, Deserializer};

pub mod contact_groups;
#[cfg(feature = "client")]
pub mod other_contacts;
pub mod people;

/// Reads a listing total as a count, none when the server does not know
/// it: a sync-token listing answers `-1`.
#[cfg(feature = "client")]
pub(crate) fn deserialize_total<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    let total = Option::<i64>::deserialize(deserializer)?;
    Ok(total.and_then(|total| u32::try_from(total).ok()))
}

#[cfg(all(test, feature = "client"))]
mod tests {
    use serde_json::from_str;

    use crate::v1::rest::{
        contact_groups::list::GpeopleContactGroupListResponse,
        people::connections::list::GpeopleConnectionListResponse,
    };

    /// A sync-token listing answers `totalItems: -1`, which reads as an
    /// unknown total, never as a failed page.
    #[test]
    fn a_negative_total_reads_as_unknown() {
        let groups = r#"{"contactGroups":[{"resourceName":"contactGroups/abc","name":"Friends"}],"nextSyncToken":"sync-2","totalItems":-1}"#;
        let page: GpeopleContactGroupListResponse = from_str(groups).unwrap();
        assert_eq!(page.contact_groups.len(), 1);
        assert_eq!(page.next_sync_token.as_deref(), Some("sync-2"));
        assert_eq!(page.total_items, None);

        let connections = r#"{"connections":[{"resourceName":"people/c1"}],"nextSyncToken":"sync-2","totalItems":-1}"#;
        let page: GpeopleConnectionListResponse = from_str(connections).unwrap();
        assert_eq!(page.connections.len(), 1);
        assert_eq!(page.total_items, None);

        let known = r#"{"connections":[],"totalItems":3}"#;
        let page: GpeopleConnectionListResponse = from_str(known).unwrap();
        assert_eq!(page.total_items, Some(3));
    }
}
