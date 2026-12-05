//! OAuth 2.1 for assistants (MCP's way: Claude, Cursor …): a user lets
//! one act as them, and it gets a token. What the MCP spec asks of a
//! server (2025-06-18), and no more:
//!
//! - `/mcp/me` (mcp.rs) answers a request without a token 401 with
//!   `WWW-Authenticate: Bearer resource_metadata=…`;
//! - `/.well-known/oauth-protected-resource[/mcp/me]` (RFC 9728) names
//!   this site its authorization server;
//! - `/.well-known/oauth-authorization-server` (RFC 8414) its endpoints;
//! - `POST /api/oauth/register` (RFC 7591): an assistant registers itself
//!   (public: no secret; its name and where it's sent back);
//! - `/oauth/authorize` (the page, oauth.mjs): the signed-in user sees who
//!   asks (the name it gave itself and where it'll be sent back) and
//!   allows or not (`POST /api/oauth/approve`, the site's sign-in only:
//!   never a token); allowed, a code (10 minutes, once, PKCE S256 only);
//! - `POST /api/oauth/token`: the code and its verifier for a token.
//!
//! The token is a session of the kind `token` as VS Code's (kept till it's
//! revoked, at `/files` among the user's connections), with `client`: an
//! assistant's. It does what the user does, and of their rights those
//! they ticked when they allowed it (or later, at `/files`: posts'
//! content only, roles.rs `GRANTABLE`; none ticked at first). Posts made
//! by it are the user's, said nowhere: what counts is what's posted.

use crate::http::{Reply, Req};
use mongodb::bson::{DateTime, Document, doc};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

/// A code's life.
const CODE_SECONDS: i64 = 600;
const NAME_MAX: usize = 100;

fn clients() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("oauth_client"))
}

fn codes() -> Option<mongodb::Collection<Document>> {
    Some(crate::db()?.collection("oauth_code"))
}

/// The indexes: codes gone once expired.
pub async fn indexes(db: &mongodb::Database) -> mongodb::error::Result<()> {
    let ttl = mongodb::options::IndexOptions::builder().expire_after(std::time::Duration::ZERO).build();
    db.collection::<Document>("oauth_code").create_index(mongodb::IndexModel::builder().keys(doc! { "expires": 1 }).options(ttl).build()).await?;
    Ok(())
}

pub fn origin(req: &Req) -> String {
    let host = req.header("host").unwrap_or("warraft.org");
    // Here (run.sh): plain http.
    let scheme = if host.starts_with("127.0.0.1") || host.starts_with("localhost") { "http" } else { "https" };
    format!("{scheme}://{host}")
}

/// The resource the tokens are for: the MCP server as the user.
pub fn resource(req: &Req) -> String {
    format!("{}/mcp/me", origin(req))
}

/// Where a protected resource's metadata is (the 401's header names it).
pub fn resource_metadata(req: &Req) -> String {
    format!("{}/.well-known/oauth-protected-resource/mcp/me", origin(req))
}

/// GET /.well-known/oauth-protected-resource[/mcp/me].
pub fn protected_resource(req: &Req) -> Reply {
    Reply::json(200, json!({
        "resource": resource(req),
        "authorization_servers": [origin(req)],
        "bearer_methods_supported": ["header"],
        "resource_name": "WarRaft",
    }).to_string())
    .header("Access-Control-Allow-Origin", "*".into())
}

/// GET /.well-known/oauth-authorization-server.
pub fn server_metadata(req: &Req) -> Reply {
    let o = origin(req);
    Reply::json(200, json!({
        "issuer": o,
        "authorization_endpoint": format!("{o}/oauth/authorize"),
        "token_endpoint": format!("{o}/api/oauth/token"),
        "registration_endpoint": format!("{o}/api/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
    }).to_string())
    .header("Access-Control-Allow-Origin", "*".into())
}

/// Where an assistant may be sent back: https, http to this machine
/// (a program's own server), or a program's own scheme (cursor://);
/// never a page's (javascript:, data:, file:) or plain http elsewhere.
pub fn redirect_ok(uri: &str) -> bool {
    let Some((scheme, rest)) = uri.split_once("://") else { return false };
    let scheme = scheme.to_ascii_lowercase();
    if uri.len() > 512 || uri.contains(['#', ' ', '\n']) || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return false;
    }
    let host = rest.split(['/', '?']).next().unwrap_or("");
    let host = host.rsplit_once('@').map(|(_, h)| h).unwrap_or(host);
    let bare = if host.starts_with('[') { host.split(']').next().map(|h| format!("{h}]")).unwrap_or_default() } else { host.split(':').next().unwrap_or("").to_string() };
    match scheme.as_str() {
        "https" => !bare.is_empty(),
        "http" => matches!(bare.as_str(), "127.0.0.1" | "localhost" | "[::1]"),
        "javascript" | "data" | "file" | "vbscript" | "blob" | "about" => false,
        _ => true,
    }
}

/// POST /api/oauth/register (RFC 7591): `{client_name, redirect_uris}`.
pub async fn register(req: &Req) -> Reply {
    let bad = |what: &str| Reply::json(400, json!({ "error": "invalid_client_metadata", "error_description": what }).to_string());
    let Some(c) = clients() else { return Reply::error(503, "no database") };
    #[derive(Deserialize)]
    struct New {
        #[serde(default)]
        client_name: String,
        #[serde(default)]
        redirect_uris: Vec<String>,
    }
    let Ok(n) = serde_json::from_slice::<New>(&req.body) else { return bad("JSON: client_name, redirect_uris") };
    let name: String = n.client_name.trim().chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    let name = if name.is_empty() { "An assistant".to_string() } else { name };
    if n.redirect_uris.is_empty() || n.redirect_uris.len() > 10 || !n.redirect_uris.iter().all(|u| redirect_ok(u)) {
        return bad("redirect_uris: https, http to 127.0.0.1 / localhost, or an app's own scheme");
    }
    let id = crate::files::new_id();
    let d = doc! { "_id": &id, "name": &name, "redirect_uris": &n.redirect_uris, "created": DateTime::now() };
    if c.insert_one(d).await.is_err() {
        return Reply::error(500, "the database");
    }
    Reply::json(201, json!({
        "client_id": id,
        "client_name": name,
        "redirect_uris": n.redirect_uris,
        "grant_types": ["authorization_code"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    }).to_string())
    .header("Access-Control-Allow-Origin", "*".into())
}

/// A client and the redirect it asks for, if it registered that one.
async fn client(id: &str, redirect: &str) -> Option<Document> {
    let cl = clients()?.find_one(doc! { "_id": id }).await.ok()??;
    let ok = cl.get_array("redirect_uris").is_ok_and(|a| a.iter().any(|u| u.as_str() == Some(redirect)));
    ok.then_some(cl)
}

/// GET /api/oauth/client?client_id=&redirect_uri=: what the page shows
/// (the name it gave itself, where it'll be sent back).
pub async fn describe(req: &Req) -> Reply {
    let (Some(id), Some(redirect)) = (req.query("client_id"), req.query("redirect_uri")) else { return Reply::error(400, "client_id, redirect_uri") };
    let Some(cl) = client(&id, &redirect).await else { return Reply::error(400, "an assistant not registered, or not with that address") };
    let to = redirect.split_once("://").map(|(s, r)| format!("{s}://{}", r.split(['/', '?']).next().unwrap_or(""))).unwrap_or_default();
    Reply::json(200, json!({ "name": cl.get_str("name").unwrap_or(""), "to": to }).to_string())
}

fn s256(verifier: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn hash(code: &str) -> String {
    Sha256::digest(code.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// `redirect` with these added to its query.
fn back_to(redirect: &str, pairs: &[(&str, &str)]) -> String {
    let mut q = form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs.iter().filter(|(_, v)| !v.is_empty()) {
        q.append_pair(k, v);
    }
    format!("{redirect}{}{}", if redirect.contains('?') { '&' } else { '?' }, q.finish())
}

/// POST /api/oauth/approve (the site's sign-in only; JSON: what
/// /oauth/authorize was given, and `allow`): where the browser goes now
/// (`{redirect}`): a code, or `access_denied`.
pub async fn approve(req: &Req) -> Reply {
    // The user's own hands: never a token (an assistant can't allow itself).
    let Some(user) = crate::auth::cookie_user(req).await else { return Reply::error(401, "sign in") };
    #[derive(Deserialize)]
    struct Ask {
        client_id: String,
        redirect_uri: String,
        #[serde(default)]
        state: String,
        #[serde(default)]
        code_challenge: String,
        #[serde(default)]
        code_challenge_method: String,
        #[serde(default)]
        resource: String,
        allow: bool,
        /// The rights of theirs the token is given (roles.rs `GRANTABLE`).
        #[serde(default)]
        rights: Vec<String>,
    }
    let Ok(a) = serde_json::from_slice::<Ask>(&req.body) else { return Reply::error(400, "not an approval") };
    let Some(cl) = client(&a.client_id, &a.redirect_uri).await else { return Reply::error(400, "an assistant not registered, or not with that address") };
    if !a.allow {
        return Reply::json(200, json!({ "redirect": back_to(&a.redirect_uri, &[("error", "access_denied"), ("state", &a.state)]) }).to_string());
    }
    if a.code_challenge_method != "S256" || a.code_challenge.len() < 43 || a.code_challenge.len() > 128 {
        return Reply::json(200, json!({ "redirect": back_to(&a.redirect_uri, &[("error", "invalid_request"), ("error_description", "PKCE S256"), ("state", &a.state)]) }).to_string());
    }
    let Some(c) = codes() else { return Reply::error(503, "no database") };
    let code = crate::auth::random_key();
    let d = doc! {
        "_id": hash(&code), "client": cl.get_str("_id").unwrap_or(""), "user": &user, "redirect_uri": &a.redirect_uri,
        "challenge": &a.code_challenge, "resource": &a.resource, "rights": crate::roles::grantable(&a.rights),
        "expires": DateTime::from_millis(DateTime::now().timestamp_millis() + CODE_SECONDS * 1000),
    };
    if c.insert_one(d).await.is_err() {
        return Reply::error(500, "the database");
    }
    Reply::json(200, json!({ "redirect": back_to(&a.redirect_uri, &[("code", &code), ("state", &a.state)]) }).to_string())
}

/// POST /api/oauth/token (a form): `grant_type=authorization_code`,
/// `code`, `redirect_uri`, `client_id`, `code_verifier`: the token.
pub async fn token(req: &Req) -> Reply {
    let fail = |e: &str, d: &str| Reply::json(400, json!({ "error": e, "error_description": d }).to_string()).header("Access-Control-Allow-Origin", "*".into());
    let form: std::collections::HashMap<String, String> = form_urlencoded::parse(&req.body).into_owned().collect();
    let get = |k: &str| form.get(k).map(String::as_str).unwrap_or("");
    if get("grant_type") != "authorization_code" {
        return fail("unsupported_grant_type", "authorization_code only");
    }
    let (Some(c), Some(db)) = (codes(), crate::db()) else { return Reply::error(503, "no database") };
    // Once: taken as it's read.
    let Ok(Some(code)) = c.find_one_and_delete(doc! { "_id": hash(get("code")) }).await else { return fail("invalid_grant", "no such code (or used)") };
    let fresh = code.get_datetime("expires").is_ok_and(|e| e.timestamp_millis() > DateTime::now().timestamp_millis());
    let matches = code.get_str("client") == Ok(get("client_id")) && code.get_str("redirect_uri") == Ok(get("redirect_uri"));
    if !fresh || !matches {
        return fail("invalid_grant", "expired, or another client's or address's");
    }
    if code.get_str("challenge") != Ok(s256(get("code_verifier")).as_str()) {
        return fail("invalid_grant", "code_verifier");
    }
    let (Ok(user), Ok(client)) = (code.get_str("user"), code.get_str("client")) else { return fail("invalid_grant", "") };
    let name = match clients() {
        Some(cc) => cc.find_one(doc! { "_id": client }).await.ok().flatten().and_then(|d| d.get_str("name").ok().map(String::from)),
        None => None,
    }
    .unwrap_or_else(|| "An assistant".into());
    let rights: Vec<String> = code.get_array("rights").map(|a| a.iter().filter_map(mongodb::bson::Bson::as_str).map(String::from).collect()).unwrap_or_default();
    match crate::auth::token_for_client(db, user, &name, client, &rights).await {
        Ok(t) => Reply::json(200, json!({ "access_token": t, "token_type": "Bearer" }).to_string()).header("Access-Control-Allow-Origin", "*".into()),
        Err(_) => Reply::error(500, "the database"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_an_assistant_may_be_sent_back() {
        for ok in ["https://claude.ai/api/mcp/auth_callback", "http://localhost:33418/callback", "http://127.0.0.1:5000/cb", "http://[::1]:8080/x", "cursor://anysphere.cursor-retrieval/oauth/callback"] {
            assert!(redirect_ok(ok), "{ok}");
        }
        for bad in ["http://evil.com/cb", "javascript://x", "data://x", "file:///etc", "https://x/#frag", "not a uri", "http://localhost.evil.com/"] {
            assert!(!redirect_ok(bad), "{bad}");
        }
    }

    #[test]
    fn pkce_s256() {
        // BASE64URL(SHA256(verifier)) without padding, as Python's hashlib
        // and base64 make it.
        assert_eq!(s256("dBjftJeZ4CVP-mJ92K9ppIVKnzSGxRu7xL9qATMhtqU"), "DvDo9m-0O0XVE3EsvwbCMXcSZwf-9uLr9K_rvrNtT14");
    }
}
