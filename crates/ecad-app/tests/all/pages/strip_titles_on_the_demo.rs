//! A page of one terminal strip is titled by its strip, and the title follows the strip's tag until somebody renames the
//! page (docs/user/terminal-strips.md, "Strip pages").

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_model::PageId;
use serde_json::{Value, json};

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

#[test]
fn a_page_of_one_strip_follows_its_tag_until_it_is_renamed() {
    let (_tmp, mut h, _) = demo("strip-titles");
    let strip = doc(&mut h).components_tagged("-X01")[0];
    let page = |h: &mut H, p: Value| {
        let mut p = p;
        p["generated"] = json!("terminal_blocks");
        PageId::parse(run(h, "newpage", p)["page"].as_str().unwrap()).unwrap()
    };
    let table = page(&mut h, json!({"strip": strip.hex()}));
    let picture = page(&mut h, json!({"strip": strip.hex(), "style": "graphic"}));
    let renamed = page(&mut h, json!({"strip": strip.hex()}));
    let every = page(&mut h, json!({}));
    run(&mut h, "renamepage", json!({"page": renamed.hex(), "title": "Field terminals -X01"}));
    let titles = |h: &mut H| [table, picture, renamed, every].map(|p| doc(h).pages()[&p].title.to_string());
    let before = titles(&mut h);
    assert!(before[0].ends_with(" -X01") && before[1].ends_with(" -X01") && before[0] != before[1], "{before:?}");

    run(&mut h, "setprop", json!({"device": strip.hex(), "key": "tag", "value": "-X75"}));
    let after = titles(&mut h);
    assert_eq!(after[..2], [before[0].replace("-X01", "-X75"), before[1].replace("-X01", "-X75")], "each follows its strip");
    assert_eq!(after[2..], before[2..], "a renamed page and a page of every strip keep their names");
    // One undo takes back the tag and the titles.
    run(&mut h, "undo", json!({}));
    h.run_steps(3);
    assert_eq!(titles(&mut h), before);
}
