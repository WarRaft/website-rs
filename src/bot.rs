//! The Discord bot (by discord-rs): its old commands answered with where
//! they went (the VS Code extension does more now); its session kept in
//! Mongo, so a restart resumes it. Runs only with DISCORD_BOT_TOKEN set
//! (the server's: here it would answer twice).

use async_trait::async_trait;
use discord::{Bot, Interaction, Log, Message, MessageSend, Session};
use futures_util::TryStreamExt;
use mongodb::bson::{Document, doc};
use mongodb::{Collection, Database};
use std::sync::Arc;

const MOVED: &str = "The bot's tools (BLP, PNG, icons, background removal and more) have grown and moved to the WarRaft extension for VS Code:\n\
Функции бота расширены и перенесены в расширение WarRaft для VS Code:\n\
https://marketplace.visualstudio.com/items?itemName=WarRaft.wc3";

/// The session's place: one document.
const STATE: &str = "discord_state";
const STATE_ID: &str = "bot_state";

struct Raft {
    state: Collection<Document>,
}

#[async_trait]
impl Bot for Raft {
    async fn interaction(&self, i: Interaction) {
        // An application command (a slash command): whichever, the answer.
        if i.interaction_type != 2 {
            return;
        }
        if let Err(e) = discord::rest::respond(&i, MOVED.into()).await {
            e.print_tree();
        }
    }

    async fn message(&self, m: Message) {
        // A person's message naming the bot.
        let me = discord::bot_user_id();
        if m.author.bot == Some(true) || me.is_empty() || !m.mentions.iter().any(|u| u.id == me) {
            return;
        }
        if let Err(e) = MessageSend::reply(&m, MOVED).send(&m.channel_id, None).await {
            e.print_tree();
        }
    }

    async fn session(&self, s: Session) {
        let set = doc! { "$set": { "session_id": s.session_id, "sequence": s.sequence.map(|n| n as i64) } };
        if let Err(e) = self.state.update_one(doc! { "_id": STATE_ID }, set).upsert(true).await {
            eprintln!("[bot] session not kept: {e}");
        }
    }

    async fn log(&self, l: Log) {
        match l {
            Log::Ready { .. } | Log::Resumed | Log::InvalidSession => println!("[bot] {l:?}"),
            _ => {}
        }
    }
}

/// The bot started (never returns), if DISCORD_BOT_TOKEN is set.
/// At start (before the schema's check): what an older bot kept beside
/// its session (nothing reads it) taken away.
pub async fn start(db: &Database) -> mongodb::error::Result<()> {
    db.collection::<Document>(STATE).update_one(doc! { "_id": STATE_ID }, doc! { "$unset": { "bot_user_id": "", "rate_limit": "" } }).await?;
    Ok(())
}

pub async fn run(db: Database) {
    let Ok(token) = std::env::var("DISCORD_BOT_TOKEN") else {
        println!("[bot] off (no DISCORD_BOT_TOKEN)");
        return;
    };
    tokio::spawn(avatars(db.clone()));
    let state = db.collection::<Document>(STATE);
    let saved = state.find_one(doc! { "_id": STATE_ID }).await.ok().flatten().unwrap_or_default();
    let session = Session {
        session_id: saved.get_str("session_id").ok().map(String::from),
        sequence: saved.get_i64("sequence").ok().map(|n| n as u64),
    };
    discord::run(token, 40.0, session, Arc::new(Raft { state })).await
}

/// What the site shows of a Discord user that they change there.
#[derive(serde::Deserialize)]
struct Face {
    avatar: Option<String>,
}

/// The users' avatars asked of Discord every 6 hours, by the bot: an
/// avatar's address is of that very picture, and once its user has another
/// Discord gives the old one no more (404). Signing in renews it too
/// (auth.rs), but they may not sign in for months.
async fn avatars(db: Database) {
    // `discord::run` has the token by then.
    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(6 * 3600));
    loop {
        tick.tick().await;
        if let Err(e) = renew_avatars(&db).await {
            eprintln!("[bot] avatars: {e}");
        }
    }
}

async fn renew_avatars(db: &Database) -> Result<(), String> {
    let users = db.collection::<Document>("user");
    let found = users.find(doc! { "bot": { "$ne": true } }).projection(doc! { "avatar": 1 }).await.map_err(|e| e.to_string())?;
    let found: Vec<Document> = found.try_collect().await.map_err(|e| e.to_string())?;
    let mut renewed = 0;
    for u in &found {
        let Ok(id) = u.get_str("_id") else { continue };
        if !id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        // One a second: the bot's rate is for its answers first.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let r = discord::rest::get(&format!("/users/{id}")).await.map_err(|e| e.key.to_string())?;
        // No such user any more: as they were.
        if r.status() == 404 {
            continue;
        }
        // Anything else (too many, Discord down): the rest next time.
        if !r.status().is_success() {
            return Err(format!("Discord answered {}, {renewed} renewed", r.status()));
        }
        let face: Face = r.json().await.map_err(|e| e.to_string())?;
        let was = u.get_str("avatar").ok();
        if face.avatar.as_deref() == was {
            continue;
        }
        // Not over what signing in put meanwhile.
        users.update_one(doc! { "_id": id, "avatar": was }, doc! { "$set": { "avatar": &face.avatar } }).await.map_err(|e| e.to_string())?;
        renewed += 1;
    }
    println!("[bot] avatars: {} users, {renewed} renewed", found.len());
    Ok(())
}
