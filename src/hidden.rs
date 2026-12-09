//! Sets of tags not wanted in the maps' list (`GET /api/maps?hide=`, the
//! launcher keeps its own): a map with all of a set's tags left out. The
//! site's pages leave tags out by `not=` instead (posts.mjs `tagFilter`,
//! kept in the browser).

use mongodb::bson::{Bson, doc};

/// Sets at most, tags in a set at most.
const SETS: usize = 50;
const TAGS: usize = 10;

/// Sets written `a,b;c` (tags as written or their ids; `;` between sets)
/// as the posts' filter (none: nothing to leave out). A set with a tag no
/// post has leaves nothing out.
pub async fn sets_of(written: &str) -> Option<Bson> {
    let mut out = Vec::new();
    for set in written.split(';').take(SETS) {
        let mut ids = Vec::new();
        let mut known = true;
        for spelling in set.split(',').map(|t| t.trim().trim_start_matches('#')).filter(|t| !t.is_empty()).take(TAGS) {
            match crate::tags::find(spelling).await {
                Some(id) => ids.push(id),
                None => known = false,
            }
        }
        if known && !ids.is_empty() {
            out.push(Bson::Document(doc! { "tags": { "$all": ids } }));
        }
    }
    (!out.is_empty()).then_some(Bson::Array(out))
}
