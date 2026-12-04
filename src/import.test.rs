use super::*;

#[test]
fn paths_from_a_file() {
    assert_eq!(resolve("topics/a.md", "b.md").unwrap(), "topics/b.md");
    assert_eq!(resolve("topics/a.md", "../img/x.png").unwrap(), "img/x.png");
    assert_eq!(resolve("a.md", "./b.md").unwrap(), "b.md");
    assert_eq!(resolve("a.md", "../../b.md"), None);
}

#[test]
fn writersides_tree_and_labels() {
    let t = r#"<instance-profile id="j" name="JASS" start-page="intro.md">
    <toc-element topic="intro.md"/>
    <toc-element topic="types.md">
        <toc-element topic="handle.md"/>
    </toc-element>
</instance-profile>"#;
    assert_eq!(tree(t), (vec!["intro.md".into(), "types.md".into(), "handle.md".into()], Some("intro.md".into())));
    let l = labels(r#"<primary-label id="ujapi" short-name="UjAPI" name="UjAPI" href="https://x">Text</primary-label>"#);
    assert_eq!(l["ujapi"], Label { name: "UjAPI".into(), short: "UjAPI".into(), href: Some("https://x".into()) });
}

fn folder(files: &[(&str, &str)]) -> Folder {
    let mut f = Folder::default();
    for (p, t) in files {
        f.texts.insert(p.to_string(), t.to_string());
        if let Some(title) = title(t) {
            f.titles.insert(p.to_string(), title);
        }
    }
    f
}

#[test]
fn a_topic_made_a_post() {
    let mut f = folder(&[("topics/a.md", "<show-structure depth=\"2\"/>\n\n# Types {id=\"types\"}\n\n## Handle {id=\"h\"}\n\n> Careful.\n> Two lines.\n{style=\"warning\"}\n\nSee [b](b.md#Some Part), [](b.md), [web](https://x.y), [none](c.md) and ![p](../img/x.png) ![q](../img/q.png).\n\n```jass\n# not a heading {x}\n```"), ("topics/b.md", "# Bee\n\ntext")]);
    f.posts.insert("topics/b.md".into(), "6b122cbadce9a7da88599813".into());
    f.pictures.insert("img/x.png".into(), "/files/1/x.png".into());
    let m = f.convert("topics/a.md");
    assert_eq!(m.title.as_deref(), Some("Types"));
    assert_eq!(m.text, "## Handle\n\n> [!WARNING]\n> Careful. Two lines.\n\nSee [b](/post/6b122cbadce9a7da88599813#some-part), [Bee](/post/6b122cbadce9a7da88599813), [web](https://x.y), [none](c.md) and ![p](/files/1/x.png) ![q](../img/q.png).\n\n```jass\n# not a heading {x}\n```");
    assert_eq!(m.broken, ["topics/c.md"]);
    assert_eq!(m.no_picture, ["img/q.png"]);
    assert_eq!(m.pictures, ["img/x.png"]);
}

#[test]
fn writersides_elements() {
    let mut f = folder(&[
        ("t/a.md", "# A\n<primary-label ref=\"ujapi\"/>\n<var name=\"ltr\" value=\"слева направо\"/>\n\n<include from=\"s.md\" element-id=\"d\"/>\n\nОт $-\\pi$ до $\\pi$, $5 и $10; `$FF`.\n\n```SQL\ncall [[[R2S|R2S.md]]](x)\n```\n\n```tex\n\\begin{equation}\nx = a\n\\end{equation}\n```\n\n<tr><td><format style=\"bold\">%ltr%</format> <a href=\"https://x\">X</a> <tooltip term=\"J\">JASS</tooltip></td></tr>\n\n<compare first-title=\"Один\" second-title=\"Два\">\n<code-block lang=\"c++\">\n1 + 2\n</code-block>\n```c++\n3\n```\n</compare>\n\n[[[См.|s.md#Часть]]]"),
        ("t/s.md", "# S\n\n<snippet id=\"d\">\nОписание [](a.md).\n</snippet>"),
    ]);
    f.posts.insert("t/s.md".into(), "6b122cbadce9a7da88599813".into());
    f.posts.insert("t/a.md".into(), "6b122cbadce9a7da88599815".into());
    f.languages.insert("sql".into(), "jass".into());
    f.labels = labels(r#"<primary-label id="ujapi" short-name="UjAPI" name="UjAPI"/>"#);
    let m = f.convert("t/a.md");
    assert_eq!(m.text, "#UjAPI\n\nОписание [A](/post/6b122cbadce9a7da88599815).\n\nОт <math>-\\pi</math> до <math>\\pi</math>, $5 и $10; `$FF`.\n\n```jass\ncall R2S(x)\n```\n\n<math>\nx = a\n</math>\n\n<tr><td>**слева направо** [X](https://x) JASS</td></tr>\n\n**Один**\n```c++\n1 + 2\n```\n**Два**\n```c++\n3\n```\n\n[См.](/post/6b122cbadce9a7da88599813#часть)");
    assert!(m.broken.is_empty(), "{:?}", m.broken);
}

#[test]
fn paragraphs_lines_joined() {
    let src = "Text one\nand two.\n\n> Quote one\n> and two.\n> [!NOTE]\n\n- item\n  goes on\n- next\n\n```jass\ncall A()\ncall B()\n```\n<math>\nx\ny\n</math>\n<tr><td>a</td></tr>\n<tr><td>b</td></tr>\n## Head\nafter\nhard  \nbreak";
    assert_eq!(unwrap(src), "Text one and two.\n\n> Quote one and two.\n> [!NOTE]\n\n- item goes on\n- next\n\n```jass\ncall A()\ncall B()\n```\n<math>\nx\ny\n</math>\n<tr><td>a</td></tr>\n<tr><td>b</td></tr>\n## Head\nafter hard\nbreak");
}

#[test]
fn writersides_tables() {
    let f = folder(&[("a.md", "# A\n<table style=\"header-row\">\n    <tr>\n        <td>Short</td>\n        <td>Full</td>\n    </tr>\n    <tr>\n        <td>1.26a</td>\n        <td>1.26.0</td>\n    </tr>\n</table>\n\n<table style=\"none\">\n<tr><td>x</td></tr>\n</table>")]);
    let t = f.convert("a.md").text;
    assert_eq!(t, "<table>\n    <tr>\n        <th>Short</th>\n        <th>Full</th>\n    </tr>\n    <tr>\n        <td>1.26a</td>\n        <td>1.26.0</td>\n    </tr>\n</table>\n\n<table>\n<tr><td>x</td></tr>\n</table>");
}

#[test]
fn writersides_procedures_and_pictures_by_name() {
    let mut f = folder(&[("topics/a.md", "# A\n<procedure>\n<step>\n\nGet it.\n\n![x](x.png)\n</step>\n<step>\nRun it.\n</step>\n</procedure>")]);
    f.pictures.insert("images/x.png".into(), "/f/1/x.png".into());
    let m = f.convert("topics/a.md");
    assert_eq!(m.text, "**1.** Get it.\n\n![x](/f/1/x.png)\n\n**2.** Run it.");
    assert_eq!(m.pictures, ["images/x.png"]);
}
