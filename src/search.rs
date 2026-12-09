//! The posts' text search (tantivy): words found in titles, texts, their
//! `<author>`s, files' names and game paths, ranked (BM25), forms of a
//! word found by its stem (Russian, English), a word mistyped by one
//! letter found too, the last one as typed so far (a prefix), a name's
//! parts (`CreateUnit` is "create unit").
//!
//! The index is in memory: made from Mongo at start, then kept in step
//! by comparing (each post's fields' hash): soon after a write (`dirty`),
//! and every minute whatever wrote (an edit, a restore, an import ...).
//! Till it's made, `find` says so (`None`) and posts.rs searches as before.

use futures_util::TryStreamExt;
use mongodb::bson::{Bson, Document, doc, oid::ObjectId};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock};
use tantivy::collector::TopDocs;
use tantivy::query::{BooleanQuery, BoostQuery, FuzzyTermQuery, Occur, Query, TermQuery};
use tantivy::schema::{Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value};
use tantivy::tokenizer::{Language, LowerCaser, RemoveLongFilter, SimpleTokenizer, Stemmer, TextAnalyzer};
use tantivy::{Index, IndexReader, IndexWriter, TantivyDocument, Term};

/// The most found for one search (ranked; a list's pages are of these).
pub const MOST: usize = 2000;

struct Fields {
    id: Field,
    /// Each as written (lower-cased, a name's parts too), and its stems.
    words: [Field; 3],
    ru: [Field; 2],
    en: [Field; 2],
}

struct Search {
    reader: IndexReader,
    writer: Mutex<IndexWriter>,
    f: Fields,
    /// Each post indexed: its fields' hash.
    known: Mutex<HashMap<String, u64>>,
}

static SEARCH: OnceLock<Search> = OnceLock::new();
static DIRTY: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// A post written: the index brought in step soon.
pub fn dirty() {
    DIRTY.notify_one();
}

fn analyzer(stem: Option<Language>) -> TextAnalyzer {
    let b = TextAnalyzer::builder(SimpleTokenizer::default()).filter(RemoveLongFilter::limit(48)).filter(LowerCaser);
    match stem {
        Some(l) => b.filter(Stemmer::new(l)).build(),
        None => b.build(),
    }
}

/// A text with its names' parts beside them: `CreateUnit` also
/// `Create Unit`, `Lords_Rock0` also `Lords Rock 0` (`_` splits anyway).
fn with_parts(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    out.push_str(s);
    let mut parts = String::new();
    let mut prev: Option<char> = None;
    let mut any = false;
    for c in s.chars() {
        if let Some(p) = prev
            && ((p.is_lowercase() && c.is_uppercase()) || (p.is_alphabetic() && c.is_ascii_digit()) || (p.is_ascii_digit() && c.is_alphabetic()))
        {
            parts.push(' ');
            any = true;
        }
        parts.push(c);
        prev = Some(c);
    }
    if any {
        out.push('\n');
        out.push_str(&parts);
    }
    out
}

fn tokens(a: &mut TextAnalyzer, s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut ts = a.token_stream(s);
    while ts.advance() {
        out.push(ts.token().text.clone());
    }
    out
}

fn make() -> Search {
    let mut b = Schema::builder();
    let opts = |name: &str| TextOptions::default().set_indexing_options(TextFieldIndexing::default().set_tokenizer(name).set_index_option(IndexRecordOption::WithFreqsAndPositions));
    let id = b.add_text_field("id", STRING | STORED);
    let words = [b.add_text_field("title", opts("words")), b.add_text_field("text", opts("words")), b.add_text_field("names", opts("words"))];
    let ru = [b.add_text_field("title_ru", opts("ru")), b.add_text_field("text_ru", opts("ru"))];
    let en = [b.add_text_field("title_en", opts("en")), b.add_text_field("text_en", opts("en"))];
    let index = Index::create_in_ram(b.build());
    index.tokenizers().register("words", analyzer(None));
    index.tokenizers().register("ru", analyzer(Some(Language::Russian)));
    index.tokenizers().register("en", analyzer(Some(Language::English)));
    let writer = index.writer(30_000_000).expect("the search's writer");
    let reader = index.reader_builder().reload_policy(tantivy::ReloadPolicy::Manual).try_into().expect("the search's reader");
    Search { reader, writer: Mutex::new(writer), f: Fields { id, words, ru, en }, known: Mutex::new(HashMap::new()) }
}

/// What a post is found by: its title, text, names (its `<author>`s, its
/// files', its game paths).
struct Row {
    id: String,
    title: String,
    text: String,
    names: String,
}

impl Row {
    fn hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&self.title, &self.text, &self.names).hash(&mut h);
        h.finish()
    }
}

async fn rows() -> Option<Vec<Row>> {
    let db = crate::db()?;
    let posts: Vec<Document> = db.collection::<Document>("post").find(doc! {}).projection(doc! { "title": 1, "text": 1, "credits": 1, "files": 1, "gamepaths": 1 }).await.ok()?.try_collect().await.ok()?;
    let strs = |d: &Document, k: &str| d.get_array(k).map(|a| a.iter().filter_map(Bson::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    let ids: Vec<String> = posts.iter().flat_map(|p| strs(p, "files")).collect();
    let mut names: HashMap<String, String> = HashMap::new();
    for chunk in ids.chunks(5000) {
        let files: Vec<Document> = db.collection::<Document>("file").find(doc! { "_id": { "$in": chunk } }).projection(doc! { "name": 1 }).await.ok()?.try_collect().await.ok()?;
        for f in files {
            if let (Ok(id), Ok(n)) = (f.get_str("_id"), f.get_str("name")) {
                names.insert(id.to_string(), n.to_string());
            }
        }
    }
    Some(
        posts
            .iter()
            .filter_map(|p| {
                let id = p.get_object_id("_id").ok()?.to_hex();
                let mut n: Vec<String> = strs(p, "credits");
                n.extend(strs(p, "files").iter().filter_map(|f| names.get(f).cloned()));
                // A game path's key (`m:units\\orc\\x`): its words.
                n.extend(strs(p, "gamepaths").iter().map(|g| g.split_once(':').map(|(_, p)| p).unwrap_or(g).replace('\\', " ")));
                Some(Row { id, title: p.get_str("title").unwrap_or("").to_string(), text: p.get_str("text").unwrap_or("").to_string(), names: n.join("\n") })
            })
            .collect(),
    )
}

/// The index brought in step with Mongo: the posts changed (their hash),
/// new or gone. How many changed.
async fn sync(s: &Search) -> Option<usize> {
    let rows = rows().await?;
    let mut known = s.known.lock().ok()?.clone();
    let mut changed = 0;
    let mut w = s.writer.lock().ok()?;
    let mut seen = std::collections::HashSet::new();
    for r in &rows {
        seen.insert(r.id.clone());
        let h = r.hash();
        if known.get(&r.id) == Some(&h) {
            continue;
        }
        w.delete_term(Term::from_field_text(s.f.id, &r.id));
        let (title, text, names) = (with_parts(&r.title), with_parts(&r.text), with_parts(&r.names));
        let mut d = TantivyDocument::default();
        d.add_text(s.f.id, &r.id);
        d.add_text(s.f.words[0], &title);
        d.add_text(s.f.words[1], &text);
        d.add_text(s.f.words[2], &names);
        for f in [s.f.ru, s.f.en] {
            d.add_text(f[0], &r.title);
            d.add_text(f[1], &r.text);
        }
        w.add_document(d).ok()?;
        known.insert(r.id.clone(), h);
        changed += 1;
    }
    let gone: Vec<String> = known.keys().filter(|k| !seen.contains(*k)).cloned().collect();
    for g in &gone {
        w.delete_term(Term::from_field_text(s.f.id, g));
        known.remove(g);
    }
    changed += gone.len();
    if changed > 0 {
        w.commit().ok()?;
        s.reader.reload().ok()?;
    }
    *s.known.lock().ok()? = known;
    Some(changed)
}

/// At start: the index made, then kept in step (soon after a write, and
/// every minute).
pub async fn start() {
    let s = SEARCH.get_or_init(make);
    let t = std::time::Instant::now();
    match sync(s).await {
        Some(n) => println!("[search] {n} posts indexed in {:.1}s", t.elapsed().as_secs_f32()),
        None => eprintln!("[search] not made (the database?)"),
    }
    tokio::spawn(async move {
        loop {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(60), DIRTY.notified()).await;
            // Several writes in a row: one sync after them.
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            let _ = sync(s).await;
        }
    });
}

/// The posts `q` finds, the best first (at most [`MOST`]); `None` till
/// the index is made. Every word must be found (in any field, a form of
/// it, mistyped by a letter; the last as a prefix).
pub fn find(q: &str) -> Option<Vec<ObjectId>> {
    let s = SEARCH.get()?;
    if s.known.lock().ok()?.is_empty() {
        return None;
    }
    Some(find_in(s, q)?.into_iter().filter_map(|id| ObjectId::parse_str(id).ok()).collect())
}

/// The ids of the posts `q` finds in `s`, the best first. A name typed
/// whole is a word as it's indexed (`CreateUnit`), its parts too.
fn find_in(s: &Search, q: &str) -> Option<Vec<String>> {
    let words = tokens(&mut analyzer(None), q);
    if words.is_empty() {
        return Some(Vec::new());
    }
    let last = words.len() - 1;
    let mut must: Vec<(Occur, Box<dyn Query>)> = Vec::new();
    let (mut ru, mut en) = (analyzer(Some(Language::Russian)), analyzer(Some(Language::English)));
    for (i, w) in words.iter().enumerate() {
        let mut any: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        let boost = [3.0, 1.0, 2.0];
        for (f, b) in s.f.words.iter().zip(boost) {
            let term = Term::from_field_text(*f, w);
            any.push((Occur::Should, Box::new(BoostQuery::new(Box::new(TermQuery::new(term.clone(), IndexRecordOption::WithFreqs)), b))));
            let n = w.chars().count();
            if i == last && n >= 2 {
                any.push((Occur::Should, Box::new(BoostQuery::new(Box::new(FuzzyTermQuery::new_prefix(term.clone(), 0, true)), b * 0.5))));
            }
            if n >= 5 {
                any.push((Occur::Should, Box::new(BoostQuery::new(Box::new(FuzzyTermQuery::new(term, 1, true)), b * 0.3))));
            }
        }
        for (fields, a) in [(s.f.ru, &mut ru), (s.f.en, &mut en)] {
            if let Some(stem) = tokens(a, w).into_iter().next() {
                for (f, b) in fields.iter().zip([3.0, 1.0]) {
                    any.push((Occur::Should, Box::new(BoostQuery::new(Box::new(TermQuery::new(Term::from_field_text(*f, &stem), IndexRecordOption::WithFreqs)), b * 0.8))));
                }
            }
        }
        must.push((Occur::Must, Box::new(BooleanQuery::new(any))));
    }
    let query = BooleanQuery::new(must);
    let searcher = s.reader.searcher();
    let top = searcher.search(&query, &TopDocs::with_limit(MOST).order_by_score()).ok()?;
    Some(
        top.into_iter()
            .filter_map(|(_, a)| {
                let d: TantivyDocument = searcher.doc(a).ok()?;
                Some(d.get_first(s.f.id)?.as_str()?.to_string())
            })
            .collect(),
    )
}

#[cfg(test)]
#[path = "search.test.rs"]
mod tests;

/// For tests: an index of these posts (id, title, text, names).
#[cfg(test)]
fn index_of(posts: &[(&str, &str, &str, &str)]) -> Search {
    let s = make();
    {
        let mut w = s.writer.lock().unwrap();
        for (id, title, text, names) in posts {
            let mut d = TantivyDocument::default();
            d.add_text(s.f.id, *id);
            d.add_text(s.f.words[0], with_parts(title));
            d.add_text(s.f.words[1], with_parts(text));
            d.add_text(s.f.words[2], with_parts(names));
            for f in [s.f.ru, s.f.en] {
                d.add_text(f[0], *title);
                d.add_text(f[1], *text);
            }
            w.add_document(d).unwrap();
            s.known.lock().unwrap().insert(id.to_string(), 0);
        }
        w.commit().unwrap();
    }
    s.reader.reload().unwrap();
    s
}
