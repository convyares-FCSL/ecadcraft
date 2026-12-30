//! What Home shows of a project on its list without opening it: its picture, and what a look at its file finds.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common::{H, close_all, small_project, tmp_dir};
use ecad_engine::Persistence;
use ecad_engine::recents::looks::{Ask, Found, Looks, Work, look, project_at, without_file};
use ecad_engine::recents::pictures::{Pictures, SIZE};
use serde_json::json;

const LONG: Duration = Duration::from_secs(60);

fn keep(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, bytes)
}

fn files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, Iterator::count)
}

/// A project with its file at `path`.
fn saved(path: &Path, seed: u64) -> H {
    let (mut h, ..) = small_project(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    h
}

fn wire(h: &mut H, y: f64) {
    h.run("wire", json!({"points": [[0, y], [30, y]], "join": false})).unwrap();
}

fn ask(file: &Path) -> Ask {
    Ask { file: file.into(), ..Ask::default() }
}

#[test]
fn a_picture_is_kept_for_each_file_follows_it_and_goes_with_it() {
    let folder = tmp_dir("home pictures").join("pictures");
    let (a, b, c) = (PathBuf::from("/p/a.ecadproj"), PathBuf::from("/p/b.ecadproj"), PathBuf::from("/p/c.ecadproj"));
    let (mut h, ..) = small_project(621);
    let page = h.first_page();
    let drawing = h.pv(|p, pg| pg.drawing_of(p, page).unwrap());
    let pictures = Pictures::new(folder.clone(), keep).unwrap();
    let read = |file: &PathBuf| {
        let (tell, told) = std::sync::mpsc::channel();
        pictures.read(file.clone(), 68, move || tell.send(()).unwrap());
        told.recv_timeout(LONG).unwrap();
        let mut got = pictures.take();
        assert_eq!(got.len(), 1);
        let (of, picture) = got.pop().unwrap();
        assert_eq!(&of, file);
        picture
    };
    assert!(read(&a).is_none(), "none yet");
    pictures.draw(a.clone(), drawing.clone(), [255, 255, 255]);
    pictures.draw(b.clone(), drawing, [30, 30, 30]);
    let [small, large] = read(&a).unwrap();
    assert_eq!((small.px, large.px), ([68, 48], SIZE));
    let mean = |rgba: &[u8]| rgba.iter().map(|v| u64::from(*v)).sum::<u64>() / rgba.len() as u64;
    assert!(large.rgba.iter().any(|v| *v < 200), "something is drawn");
    let [_, dark] = read(&b).unwrap();
    assert!(mean(&large.rgba) > 200 && mean(&dark.rgba) < 130, "each on its own sheet");

    // Its file is somewhere else now, and the other is taken off the list.
    pictures.moved(a.clone(), c.clone());
    pictures.forget(b.clone());
    assert!(read(&a).is_none() && read(&b).is_none() && read(&c).is_some());
    assert_eq!(files(&folder), 1);
    // A picture of a file no list has goes.
    pictures.only(vec![b]);
    assert!(pictures.settle(LONG));
    assert_eq!(files(&folder), 0);
}

/// A name in the pictures' folder says nothing of the project.
#[test]
fn a_picture_that_cannot_be_kept_is_no_picture() {
    fn refuse(_: &Path, _: &[u8]) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }
    let folder = tmp_dir("home no pictures").join("pictures");
    let (mut h, ..) = small_project(622);
    let page = h.first_page();
    let drawing = h.pv(|p, pg| pg.drawing_of(p, page).unwrap());
    let pictures = Pictures::new(folder.clone(), refuse).unwrap();
    pictures.draw("/p/a.ecadproj".into(), drawing, [255, 255, 255]);
    pictures.read("/p/a.ecadproj".into(), 68, || {});
    assert!(pictures.settle(LONG));
    assert!(pictures.take()[0].1.is_none() && !folder.exists());
}

#[test]
fn a_look_finds_a_file_that_is_gone_and_work_that_is_not_in_it() {
    let dir = tmp_dir("home looks");
    let path = dir.join("Panel A.ecadproj");
    let mut h = saved(&path, 623);
    let id = h.p(|p| p.id);
    assert_eq!(look(&ask(&path)), Found::default(), "open here: nothing to say");
    // It ends without closing, with a step the file has not.
    wire(&mut h, 200.0);
    drop(h);
    let before = std::fs::read(&path).unwrap();
    assert_eq!(look(&ask(&path)), Found { work: Some(Work::Kept), ..Found::default() });
    assert_eq!(look(&ask(&path)).work, Some(Work::Kept), "a look takes nothing away");
    assert!(std::fs::read(&path).unwrap() == before);
    assert_eq!(project_at(&path).unwrap(), id);

    // What was kept cannot be read.
    let journal = ecad_file::journal::beside(&path);
    let kept = std::fs::read(&journal).unwrap();
    std::fs::write(&journal, b"not a journal\nat all\n").unwrap();
    assert_eq!(look(&ask(&path)).work, Some(Work::Unsure));
    std::fs::write(&journal, kept).unwrap();

    // Opened and closed, it is all in the file.
    let mut h = crate::common::reopen(&path.display().to_string(), 7);
    close_all(&mut h.s);
    drop(h);
    assert_eq!(look(&ask(&path)), Found::default());

    let away = dir.join("Elsewhere.ecadproj");
    std::fs::rename(&path, &away).unwrap();
    assert_eq!(look(&ask(&path)), Found { gone: true, ..Found::default() });
    assert_eq!(project_at(&away).unwrap(), id, "the same project, wherever its file is");
    assert_ne!(
        project_at(&{
            let other = dir.join("Other.ecadproj");
            close_all(&mut saved(&other, 624).s);
            other
        })
        .unwrap(),
        id
    );
}

#[test]
fn a_look_finds_the_daily_copies_of_a_file_that_is_gone() {
    let dir = tmp_dir("home copies");
    let (path, copies) = (dir.join("Panel A.ecadproj"), dir.join("copies"));
    let mut h = saved(&path, 625);
    let daily = ecad_engine::copies::Daily { folder: copies.clone(), keep: 7, day: "2030-03-01".into() };
    h.project.want_daily_copy(&mut h.s, daily).unwrap();
    h.project.settle_daily_copy(&mut h.s, LONG).unwrap();
    close_all(&mut h.s);
    drop(h);
    std::fs::remove_file(&path).unwrap();
    let found = look(&Ask { copies: vec![dir.join("none"), copies], ..ask(&path) });
    assert_eq!(found, Found { gone: true, copies: true, ..Found::default() });
}

/// The work of a project that never had a file is in the settings folder.
#[test]
fn projects_with_no_file_and_work_kept_are_named_and_let_go_of() {
    let settings = tmp_dir("home untitled");
    assert_eq!(without_file(&settings), []);
    let (mut h, ..) = small_project(626);
    h.cfg(|p| {
        p.storage.persistence = Persistence::File;
        p.display.view_settings = ecad_engine::cables::views::Settings::at(settings.clone());
    });
    wire(&mut h, 200.0);
    h.run("projectprops", json!({"title": "Pump panel"})).unwrap();
    h.p(|p| p.id);
    assert_eq!(without_file(&settings), [], "it is open");
    drop(h);
    let found = without_file(&settings);
    assert_eq!(found.iter().map(|u| u.title.as_str()).collect::<Vec<_>>(), ["Pump panel"]);
    assert!(found[0].worked_ms > 0);
    // Let go of, it is not offered again, and its work is still there.
    let work = std::fs::read(&found[0].journal).unwrap();
    let kept = ecad_engine::project::journal::let_go(&found[0].journal).unwrap();
    assert_eq!(without_file(&settings), []);
    assert_eq!(std::fs::read(kept).unwrap(), work);
}

/// The project changed last is the newest, whichever journal the disk took last: a busy disk takes a change seconds after it was
/// made.
#[test]
fn the_newest_project_with_no_file_is_the_one_changed_last() {
    let settings = tmp_dir("home newest");
    let titles = ["First", "Second", "Last"];
    for (seed, title) in (627..).zip(titles) {
        let (mut h, ..) = small_project(seed);
        h.cfg(|p| {
            p.storage.persistence = Persistence::File;
            p.display.view_settings = ecad_engine::cables::views::Settings::at(settings.clone());
        });
        h.run("projectprops", json!({"title": title})).unwrap();
        drop(h);
        // The next change is made at a later time.
        std::thread::sleep(Duration::from_millis(3));
    }
    let named = || without_file(&settings).into_iter().map(|u| u.title).collect::<Vec<_>>();
    // Written in the opposite order.
    for u in without_file(&settings) {
        let back = titles.iter().position(|t| *t == u.title).unwrap() as u64;
        let at = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000 - back);
        std::fs::File::options().write(true).open(&u.journal).unwrap().set_modified(at).unwrap();
    }
    assert_eq!(named(), ["Last", "Second", "First"]);
    let newest = without_file(&settings)[0].journal.clone();
    let (found, said) = ecad_engine::project::journal::untitled_journals(&settings);
    assert_eq!(found[0].path(), newest, "the one the start opens: {said:?}");
}

#[test]
fn looks_go_on_beside_the_window_one_at_a_time_for_each_file() {
    let dir = tmp_dir("home beside");
    let gone = dir.join("gone.ecadproj");
    let mut looks = Looks::default();
    let (tell, told) = std::sync::mpsc::channel();
    let again = tell.clone();
    looks.ask(ask(&gone), move || tell.send(()).unwrap());
    // The same file again before the first is taken: no second look.
    looks.ask(ask(&gone), move || again.send(()).unwrap());
    told.recv_timeout(LONG).unwrap();
    let news = looks.settle(LONG);
    assert_eq!(news.files.get(&gone).map(|f| f.gone), Some(true));
    assert!(told.recv().is_err(), "asked once");
    looks.find_without_file(dir, || {});
    let end = std::time::Instant::now() + LONG;
    let mut counted = None;
    while counted.is_none() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
        counted = looks.take().without_file;
    }
    assert_eq!(counted, Some(Vec::new()));
}

#[test]
fn a_project_is_renamed_only_when_nothing_is_replaced_and_no_work_is_left_behind() {
    use ecad_engine::recents::rename::{RenameError as E, rename};
    let dir = tmp_dir("rename");
    let file = dir.join("Panel A.ecadproj");
    std::fs::write(&file, b"a").unwrap();
    std::fs::write(dir.join("Panel B.ecadproj"), b"b").unwrap();
    for (name, refused) in [("", "Name"), ("CON", "Name"), ("a/b", "Character"), ("a\\b", "Character"), ("what?", "Character"), ("Panel B", "Taken")]
    {
        let e = rename(&file, name).unwrap_err();
        assert!(format!("{e:?}").starts_with(refused), "{name}: {e:?}");
    }
    let held = ecad_store::WriterLock::try_acquire(&file, "another window").unwrap();
    assert!(matches!(rename(&file, "New"), Err(E::Open)));
    drop(held);
    let journal = ecad_file::journal::beside(&file);
    std::fs::write(&journal, b"work").unwrap();
    assert!(matches!(rename(&file, "New"), Err(E::WorkKept)));
    std::fs::remove_file(&journal).unwrap();
    assert_eq!(rename(&file, "Panel A").unwrap(), file, "the name it has");
    // A dot is part of the name, and so is the letter case.
    let mut at = file;
    for name in ["Panel 1.2", "PANEL 1.2"] {
        at = rename(&at, name).unwrap();
        assert_eq!(at, dir.join(format!("{name}.ecadproj")));
        assert_eq!(std::fs::read(&at).unwrap(), b"a");
    }
    let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left, ["PANEL 1.2.ecadproj", "Panel B.ecadproj"]);
    assert_eq!(std::fs::read(dir.join("Panel B.ecadproj")).unwrap(), b"b");
    assert!(matches!(rename(&dir.join("Away.ecadproj"), "New"), Err(E::Gone)));
}
