use rattle_native::{Node, Progress, Runtime};

#[test]
fn progress_clamps_without_mutating_signals() {
    let mut ui =
        Runtime::load("RSH15 1 Goal\nG n 20\nG m 80\nN P n m\nN P -1 10\nS 1:0:0 2:0:1").unwrap();
    for (value, max, fraction) in [
        (20, 80, 0.25),
        (1, 0, 0.),
        (1, -1, 0.),
        (i64::MIN, 1, 0.),
        (i64::MAX, 1, 1.),
        (i64::MAX, i64::MAX, 1.),
    ] {
        ui.set_many(&[("n", value), ("m", max)]).unwrap();
        assert_eq!(ui.value("n"), Some(value));
        let Node::Progress(p) = ui.nodes().next().unwrap() else {
            panic!()
        };
        assert_eq!(*p, Progress { value, max });
        assert_eq!(p.fraction(), fraction);
    }
}

#[test]
fn malformed_visual_bindings_are_rejected_before_mount() {
    let data = r#"RSH15 1 Charts
G n 3
Q name ""
J list
V rows Row id:number,title:string,n:number
B groups groupBy rows - - n -
N P n 100
N Z bar rows title n
N Z line groups key count
S 1:0:0 2:0:1 3:0:2"#;
    Runtime::load(data).unwrap();
    for (from, to) in [
        ("RSH15", "RSH14"),
        ("n 100", "name 100"),
        ("n 100", "n"),
        ("n 100", "3 4 5"),
        ("bar rows", "pie rows"),
        ("bar rows", "bar list"),
        ("title n", "bad n"),
        ("title n", "title title"),
        ("key count", "key sum"),
        ("key count", "key id"),
        ("key count", "id count"),
        ("key count", "key key"),
        ("key count", "key count more"),
    ] {
        assert!(Runtime::load(&data.replace(from, to)).is_err(), "{to}");
    }
    assert!(Runtime::load("RSH14 1 Old\nN Z bar rows x y\nS 1:0:0").is_err());
}
