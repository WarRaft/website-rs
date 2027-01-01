//! What the game's own tables say of its models (examples/import_game.rs):
//! each model's name, description and tags, by its path as the game
//! names it (lowercase, `\`). Read from the game's archives as the World
//! Editor reads them: units (`Units\UnitUI.slk` their models, `UnitData`
//! their race, `UnitBalance` buildings, `*UnitStrings.txt` their names
//! and tips), doodads (`Doodads\Doodads.slk`) and destructables
//! (`Units\DestructableData.slk`: their models, variations, categories;
//! names in `UI\WorldEditStrings.txt`, categories in
//! `UI\WorldEditData.txt`; tilesets not tags: most are in many). A model several things use: the first's
//! name (units first, by id), the others named in its description, all
//! their tags.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A model's: its name, description, tags (spellings, as `<tags>` takes them).
#[derive(Debug, Default, Clone)]
pub struct Info {
    pub title: String,
    pub about: String,
    pub tags: BTreeSet<String>,
    /// Others that use it too (their names).
    pub also: Vec<String>,
    /// Its button in the game (`Art`: a path, lowercase, with its extension).
    pub icon: Option<String>,
}

/// A profile (`[id]` sections of `Key=Value`), several files over each
/// other: a key's first value kept.
#[derive(Default)]
struct Profile(HashMap<String, HashMap<String, String>>);

impl Profile {
    fn add(&mut self, text: &str) {
        let mut at: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("//") || line.is_empty() {
                continue;
            }
            if let Some(id) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                at = Some(id.to_string());
                continue;
            }
            let (Some(id), Some((k, v))) = (&at, line.split_once('=')) else { continue };
            let v = v.trim();
            let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
            self.0.entry(id.clone()).or_default().entry(k.trim().to_ascii_lowercase()).or_insert_with(|| v.to_string());
        }
    }

    fn get(&self, id: &str, key: &str) -> Option<&str> {
        self.0.get(id)?.get(key).map(String::as_str).filter(|v| !v.is_empty())
    }
}

/// A SLK table: each row by its first column, a column by its name.
struct Slk {
    cols: HashMap<String, u32>,
    rows: Vec<HashMap<u32, String>>,
}

impl Slk {
    fn read(text: &str) -> Slk {
        let doc = slk_rs::parse(text);
        let t = slk_rs::Table::new(&doc);
        let cols = (1..=t.cols()).map(|c| (t.text(1, c), c)).collect();
        let rows = (2..=t.rows()).map(|r| (1..=t.cols()).map(|c| (c, t.text(r, c))).filter(|(_, v)| !v.is_empty()).collect()).collect();
        Slk { cols, rows }
    }

    fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        self.rows.iter().map(|r| Row(self, r))
    }
}

struct Row<'a>(&'a Slk, &'a HashMap<u32, String>);

impl<'a> Row<'a> {
    fn get(&self, col: &str) -> &'a str {
        self.0.cols.get(col).and_then(|c| self.1.get(c)).map(|s| s.trim_matches('"')).filter(|s| *s != "_" && *s != "-").unwrap_or("")
    }
}

/// The game's text cleaned: colours out, `|n` a line break.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '|' {
            out.push(c);
            continue;
        }
        match it.peek().map(|c| c.to_ascii_lowercase()) {
            Some('c') => {
                it.next();
                for _ in 0..8 {
                    it.next();
                }
            }
            Some('r') => {
                it.next();
            }
            Some('n') => {
                it.next();
                out.push('\n');
            }
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// A model's path as the game names it (no extension: `.mdx` put on).
fn path_of(file: &str) -> String {
    let p = file.trim().replace('/', "\\").to_ascii_lowercase();
    let p = p.strip_suffix(".mdl").or_else(|| p.strip_suffix(".mdx")).unwrap_or(&p).to_string();
    format!("{p}.mdx")
}

/// A race's tag (`UnitData`'s `race`).
fn race_tag(race: &str) -> Option<&'static str> {
    Some(match race {
        "human" => "human",
        "orc" => "orc",
        "undead" => "undead",
        "nightelf" => "night-elf",
        "naga" => "naga",
        "creeps" => "creep",
        "demon" => "demon",
        "critters" => "critter",
        "commoner" => "commoner",
        _ => return None,
    })
}

/// A category's tag (the World Editor's doodad and destructable
/// categories, as its strings name them).
fn category_tag(name: &str) -> Option<&'static str> {
    Some(match name {
        "Environment" => "environment",
        "Props" => "prop",
        "Structures" => "structure",
        "Water" => "water",
        "Cliff/Terrain" => "terrain",
        "Cinematic" => "cinematic",
        "Bridges/Ramps" => "bridge",
        "Trees/Destructibles" => "tree",
        "Pathing Blockers" => "pathing-blocker",
        _ => return None,
    })
}

/// World Editor's strings.
fn we_strings(text: &dyn Fn(&str) -> String) -> Profile {
    let mut strings = Profile::default();
    for f in ["UI\\WorldEditStrings.txt", "UI\\WorldEditGameStrings.txt"] {
        strings.add(&text(f));
    }
    strings
}

/// A name as a table has it: itself, or the string it names.
fn we_name(strings: &Profile, s: &str) -> String {
    if s.starts_with("WESTRING") { strings.get("WorldEditStrings", &s.to_ascii_lowercase()).map(String::from).unwrap_or_default() } else { s.to_string() }
}

/// The infos of the game's models, read through `read` (a file of the
/// game's, the archives over each other).
pub fn infos(read: impl Fn(&str) -> Option<Vec<u8>>) -> HashMap<String, Info> {
    let text = |n: &str| read(n).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let strings = we_strings(&text);
    let we = |s: &str| we_name(&strings, s);
    let mut data = Profile::default();
    data.add(&text("UI\\WorldEditData.txt"));
    // A section's letters: their names (categories).
    let named = |section: &str| -> HashMap<String, String> {
        data.0.get(section).map(|m| m.iter().map(|(k, v)| (k.to_ascii_uppercase(), we(v.split(',').next().unwrap_or("")))).collect()).unwrap_or_default()
    };
    let dood_cats = named("DoodadCategories");
    let dest_cats = named("DestructibleCategories");
    let mut units = Profile::default();
    for race in ["Human", "Orc", "Undead", "NightElf", "Neutral", "Campaign"] {
        units.add(&text(&format!("Units\\{race}UnitStrings.txt")));
    }

    // Their buttons (`Art`, the first of several).
    let mut func = Profile::default();
    for race in ["Human", "Orc", "Undead", "NightElf", "Neutral", "Campaign"] {
        func.add(&text(&format!("Units\\{race}UnitFunc.txt")));
    }
    let mut icons: HashMap<String, Vec<(String, String)>> = HashMap::new();

    // (Each a model's, in order: units first, by id.)
    let mut found: BTreeMap<String, Vec<(String, String, BTreeSet<String>)>> = BTreeMap::new();
    let mut add = |path: String, title: String, about: String, tags: BTreeSet<String>| found.entry(path).or_default().push((title, about, tags));

    let ui = Slk::read(&text("Units\\unitUI.slk"));
    let unit_data = Slk::read(&text("Units\\UnitData.slk"));
    let balance = Slk::read(&text("Units\\UnitBalance.slk"));
    let race: HashMap<&str, &str> = unit_data.rows().map(|r| (r.get("unitID"), r.get("race"))).collect();
    let building: BTreeSet<&str> = balance.rows().filter(|r| r.get("isbldg") == "1").map(|r| r.get("unitBalanceID")).collect();
    let mut list: Vec<_> = ui.rows().filter(|r| !r.get("file").is_empty()).collect();
    list.sort_by_key(|r| r.get("unitUIID").to_string());
    for r in list {
        let id = r.get("unitUIID");
        let name = units.get(id, "name").map(plain).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let mut tags = BTreeSet::new();
        if let Some(t) = race.get(id).copied().and_then(race_tag) {
            tags.insert(t.to_string());
        }
        let hero = id.chars().next().is_some_and(|c| c.is_ascii_uppercase());
        tags.insert(if hero { "hero" } else if building.contains(id) { "building" } else { "unit" }.to_string());
        if r.get("campaign") == "1" {
            tags.insert("campaign".into());
        }
        let about = units.get(id, "ubertip").map(plain).unwrap_or_default();
        // A campaign's hero is someone: Thrall (Far Seer).
        let proper = units.get(id, "propernames").map(|n| plain(n.split(',').next().unwrap_or(""))).unwrap_or_default();
        let name = if hero && r.get("campaign") == "1" && !proper.is_empty() && proper != name { format!("{proper} ({name})") } else { name };
        let path = path_of(r.get("file"));
        if let Some(art) = func.get(id, "art").map(|a| a.split(',').next().unwrap_or("").trim().replace('/', "\\").to_lowercase()).filter(|a| !a.is_empty()) {
            let art = if art.ends_with(".blp") || art.ends_with(".tga") { art } else { format!("{art}.blp") };
            icons.entry(path.clone()).or_default().push((name.clone(), art));
        }
        add(path.clone(), name.clone(), about, tags.clone());
        let mut portrait = tags;
        portrait.insert("portrait".into());
        add(path.replace(".mdx", "_portrait.mdx"), match name.strip_suffix(')') {
            Some(n) => format!("{n}, portrait)"),
            None => format!("{name} (portrait)"),
        }, String::new(), portrait);
    }

    // Doodads and destructables: each variation a model.
    for (table, id_col, kind, cats) in [("Doodads\\Doodads.slk", "doodID", "doodad", &dood_cats), ("Units\\DestructableData.slk", "DestructableID", "destructable", &dest_cats)] {
        let t = Slk::read(&text(table));
        for r in t.rows() {
            let file = r.get("file");
            let name = we(r.get("Name"));
            if file.is_empty() || name.is_empty() || r.get(id_col).is_empty() {
                continue;
            }
            let mut tags = BTreeSet::from([kind.to_string()]);
            if let Some(c) = cats.get(r.get("category")).and_then(|c| category_tag(c)) {
                tags.insert(c.to_string());
            }
            let n: usize = r.get("numVar").parse().unwrap_or(1).max(1);
            let base = path_of(file);
            let stem = base.strip_suffix(".mdx").unwrap_or(&base).to_string();
            add(base.clone(), name.clone(), String::new(), tags.clone());
            for i in 0..n {
                let title = if n > 1 { format!("{name} {}", i + 1) } else { name.clone() };
                add(format!("{stem}{i}.mdx"), title, String::new(), tags.clone());
            }
        }
    }

    found
        .into_iter()
        .map(|(path, mut uses)| {
            // Named by the melee's (Raider, not Nazgrel who rides one);
            // the campaign's only if only the campaign has it.
            let campaign = |t: &BTreeSet<String>| t.contains("campaign");
            uses.sort_by_key(|u| campaign(&u.2));
            let only_campaign = uses.iter().all(|u| campaign(&u.2));
            let mut info = Info::default();
            for (title, about, mut tags) in uses {
                if !only_campaign {
                    tags.remove("campaign");
                }
                if info.title.is_empty() {
                    info.title = title;
                    info.about = about;
                } else if title != info.title && !info.also.contains(&title) {
                    info.also.push(title);
                }
                info.tags.extend(tags);
            }
            // The button of the one it's named after.
            info.icon = icons.get(&path).and_then(|l| l.iter().find(|(n, _)| *n == info.title).or(l.first())).map(|(_, a)| a.clone());
            (path, info)
        })
        .collect()
}

/// The portraits the destructables' table gives (`portraitmodel`): whose
/// (a model's path: its portrait's), each variation's.
pub fn portraits(read: impl Fn(&str) -> Option<Vec<u8>>) -> BTreeMap<String, String> {
    let t = Slk::read(&read("Units\\DestructableData.slk").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default());
    let mut out = BTreeMap::new();
    for r in t.rows().filter(|r| !r.get("portraitmodel").is_empty() && !r.get("file").is_empty()) {
        let (model, portrait) = (path_of(r.get("file")), path_of(r.get("portraitmodel")));
        let stem = model.strip_suffix(".mdx").unwrap_or(&model).to_string();
        let n: usize = r.get("numVar").parse().unwrap_or(1).max(1);
        for m in std::iter::once(model.clone()).chain((0..n).map(|i| format!("{stem}{i}.mdx"))) {
            out.entry(m).or_insert_with(|| portrait.clone());
        }
    }
    out
}

/// The tables' things of several variations (`numVar`): the path they
/// begin with (`file`, lowercase, no extension: the game puts a number
/// on it), how many at most any row says.
pub fn sets(read: impl Fn(&str) -> Option<Vec<u8>>) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for table in ["Units\\DestructableData.slk", "Doodads\\Doodads.slk"] {
        let t = Slk::read(&read(table).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default());
        for r in t.rows().filter(|r| !r.get("file").is_empty()) {
            let n: usize = r.get("numVar").parse().unwrap_or(1);
            if n > 1 {
                let base = path_of(r.get("file"));
                let most = out.entry(base.trim_end_matches(".mdx").to_string()).or_default();
                *most = n.max(*most);
            }
        }
    }
    out
}

/// A look the destructables' table gives a model: its replaceable texture.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub name: String,
    /// `texID`.
    pub id: u32,
    /// `texFile`, lowercase, as `.blp`.
    pub texture: String,
}

/// The looks of each model (each variation's; a dead tree's and a lightweight one's
/// are their tree's), in the table's order, each texture once.
pub fn looks(read: impl Fn(&str) -> Option<Vec<u8>>) -> HashMap<String, Vec<Look>> {
    let text = |n: &str| read(n).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let strings = we_strings(&text);
    let mut out: HashMap<String, Vec<Look>> = HashMap::new();
    for r in Slk::read(&text("Units\\DestructableData.slk")).rows() {
        let (file, texture, Ok(id)) = (r.get("file"), r.get("texFile"), r.get("texID").parse::<u32>()) else { continue };
        let name = we_name(&strings, r.get("Name"));
        if file.is_empty() || texture.is_empty() || name.is_empty() {
            continue;
        }
        let texture = texture.replace('/', "\\").to_ascii_lowercase();
        let texture = format!("{}.blp", texture.trim_end_matches(".tga").trim_end_matches(".blp"));
        let base = path_of(file);
        let stem = base.strip_suffix(".mdx").unwrap_or(&base);
        let n: usize = r.get("numVar").parse().unwrap_or(1).max(1);
        let models = std::iter::once(stem.to_string()).chain((0..n).flat_map(|i| ["", "d", "s"].map(|x| format!("{stem}{i}{x}"))));
        for m in models {
            let l = out.entry(format!("{m}.mdx")).or_default();
            if !l.iter().any(|x| x.texture == texture) {
                l.push(Look { name: name.clone(), id, texture: texture.clone() });
            }
        }
    }
    out
}

/// The models `names` the tables don't name, named after one they do:
/// a variation of it (`…_V1`, a tree's `…0D` `…0S`, a portrait), else
/// by its folder (cliffs, their ramps) or nothing.
pub fn fill(infos: &mut HashMap<String, Info>, names: &[String]) {
    for name in names {
        let l = name.to_ascii_lowercase();
        if infos.contains_key(&l) {
            continue;
        }
        let stem = l.strip_suffix(".mdx").unwrap_or(&l);
        let file = name.rsplit('\\').next().unwrap_or(name).trim_end_matches(".mdx").trim_end_matches(".MDX");
        // A variation: its own (as the tables name it) and what it adds.
        let mut tried: Vec<(String, String)> = Vec::new();
        if let Some((base, n)) = stem.rsplit_once("_v").filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()) {
            tried.push((format!("{base}.mdx"), format!("variation {n}")));
        }
        if let Some(base) = stem.strip_suffix("_portrait") {
            if let Some((b, n)) = base.rsplit_once("_v").filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit())) {
                tried.push((format!("{b}.mdx"), format!("variation {n}, portrait")));
            }
            tried.push((format!("{base}.mdx"), "portrait".into()));
        }
        let last = stem.chars().last().unwrap_or(' ');
        if matches!(last, 'd' | 's') && stem[..stem.len() - 1].ends_with(|c: char| c.is_ascii_digit()) {
            tried.push((format!("{}.mdx", &stem[..stem.len() - 1]), if last == 'd' { "dead".into() } else { "lightweight".into() }));
        }
        let found = tried.iter().find_map(|(p, what)| infos.get(p).map(|i| (i.clone(), what.clone())));
        let info = match found {
            Some((i, what)) => {
                let mut tags = i.tags.clone();
                if what.contains("portrait") {
                    tags.insert("portrait".into());
                }
                Info { title: format!("{} ({what})", i.title), about: String::new(), tags, also: Vec::new(), icon: if what.contains("portrait") { None } else { i.icon.clone() } }
            }
            None => {
                let folder = l.split('\\').nth(2).unwrap_or("");
                let (kind, what) = match folder {
                    "cliffs" => ("cliff", "Cliff"),
                    "cityCliffs" | "citycliffs" => ("cliff", "City cliff"),
                    "clifftrans" => ("cliff", "Cliff ramp"),
                    "citycliffTrans" | "cityclifftrans" => ("cliff", "City cliff ramp"),
                    _ => continue,
                };
                // Its corners' heights and its variation: CliffsCCAC0 → CCAC 0.
                let code: String = file.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
                let corners: String = file[..file.len() - code.len()].chars().rev().take_while(|c| c.is_ascii_uppercase()).collect::<String>().chars().rev().collect();
                Info { title: format!("{what} {corners} {code}").trim().to_string(), about: String::new(), tags: BTreeSet::from([kind.to_string(), "terrain".to_string()]), also: Vec::new(), icon: None }
            }
        };
        infos.insert(l, info);
    }
}
