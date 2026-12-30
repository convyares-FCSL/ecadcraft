//! A place in the parts list: there is always room between two of them, and what is moved again and again stays short.

use ecad_model::objects::item_order::Place;

#[test]
fn there_is_a_place_before_after_and_between() {
    let mut all = vec![Place::between(None, None).unwrap()];
    for _ in 0..500 {
        all.push(Place::between(all.last(), None).unwrap());
        all.insert(0, Place::between(None, all.first()).unwrap());
    }
    assert!(all.is_sorted() && all.iter().all(|p| p.as_str().len() <= 4), "one after the other takes no longer place");
    // Halfway, over and over, on either side of the last one.
    for right in [true, false] {
        let (mut a, mut b) = (all[3].clone(), all[4].clone());
        for _ in 0..100 {
            let m = Place::between(Some(&a), Some(&b)).unwrap();
            assert!(a < m && m < b, "{a} {m} {b}");
            assert_eq!(Place::new(m.as_str()).as_ref(), Some(&m), "it reads back");
            if right { a = m } else { b = m }
        }
    }
    assert_eq!(Place::between(Some(&all[4]), Some(&all[4])), None, "none between two of one place");
    assert_eq!(Place::between(Some(&all[5]), Some(&all[4])), None);
    // Hundreds of moves into one gap get long: the caller spaces its rows out again.
    let (a, mut b) = (all[3].clone(), all[4].clone());
    let n = std::iter::from_fn(|| Place::between(Some(&a), Some(&b)).inspect(|m| b = m.clone())).take(5000).count();
    assert!((300..5000).contains(&n), "{n}");
    for (a, b) in [(Some(&all[3]), Some(&all[4])), (Some(&all[3]), None), (None, Some(&all[3])), (None, None)] {
        let some = Place::several(a, b, 40).unwrap();
        let held = a.into_iter().chain(&some).chain(b).collect::<Vec<_>>();
        assert!(some.len() == 40 && held.windows(2).all(|w| w[0] < w[1]), "{some:?}");
    }
    let even = Place::spread(2000);
    assert!(even.len() == 2000 && even.windows(2).all(|w| w[0] < w[1] && Place::between(Some(&w[0]), Some(&w[1])).is_some()));
}

#[test]
fn what_no_one_placed_stands_by_its_words_and_can_be_moved_among() {
    let at = |words: &str| Place::natural(words, 7);
    let order = ["", "-K2", "-K2.1", "-K10", "-K10A", "-X1", "Cable tie", "Schütz"].map(at);
    assert!(order.is_sorted(), "{order:?}");
    assert_ne!(Place::natural("Tie", 1), Place::natural("Tie", 2), "two parts of the same words");
    for w in order.windows(2) {
        let m = Place::between(Some(&w[0]), Some(&w[1])).unwrap();
        assert!(w[0] < m && m < w[1]);
    }
    for p in &order {
        assert_eq!(Place::new(p.as_str()).as_ref(), Some(p));
        assert!(Place::between(Some(p), None).unwrap() > *p && Place::between(None, Some(p)).unwrap() < *p);
    }
    assert!(Place::new("").is_none() && Place::new("a!").is_none() && Place::new("a b").is_none());
}
