#![cfg(feature = "sqlite")]
use rattle_native::{Runtime, bridge::Field};
use rusqlite::Connection;
use std::path::PathBuf;

const BOOKS: &str = r#"RSH24 1 Paged
V books Book id:number,title:string,pages:number
Q filter ""
G selected 0
P books library
B matches count books filter - - all
B read count books filter - - done
N G books filter|selected 8|title 4 Title|pages 1 Pages
N L {matches}
S 1:0:0 2:0:1"#;

struct Temp(PathBuf);
impl Temp {
    fn new(label: &str, bundle: &str) -> Self {
        let root = std::env::temp_dir().join(format!("rsh-paging-{label}-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        drop(Runtime::load_in(bundle, &root).unwrap());
        Self(root)
    }
    fn db(&self) -> Connection {
        Connection::open(self.0.join("library/books.sqlite3")).unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn one_hundred_thousand_rows_load_only_the_eight_row_window() {
    let dir = Temp::new("large", BOOKS);
    dir.db()
        .execute_batch(
            "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<100000)
        INSERT INTO records SELECT x*3,x-1,x%2,x%100,printf('Book %06d',x) FROM n;
        UPDATE metadata SET last_id=300000;
        CREATE INDEX book_pages ON records(f0_pages, position);",
        )
        .unwrap();
    let mut ui = Runtime::load_with_list_limit(BOOKS, Some(&dir.0), 1).unwrap();
    let (table, rows) = ui.table(0).unwrap();
    assert_eq!(rows.len(), 100_000);
    assert_eq!(rows.resident_range(), 0..8);
    assert_eq!(rows.rows().len(), 8);
    assert_eq!(rows.tasks().count(), 8);
    assert_eq!(rows.id_at(8), None);
    assert!(rows.record(8).is_none());
    assert_eq!(table.window(rows), 0..8);
    assert_eq!(ui.value("matches"), Some(100000));
    assert_eq!(ui.value("read"), Some(50000));
    assert_eq!(ui.table_id_at(0, 99_999).unwrap(), 300000);
    assert!(ui.table_id_at(0, 100_000).is_err());
    ui.scroll_table(0, isize::MAX).unwrap();
    let (_, rows) = ui.table(0).unwrap();
    assert_eq!(rows.resident_range(), 99992..100000);
    assert_eq!(rows.id_at(99999), Some(300000));
    assert_eq!(rows.id_at(0), None);
    assert!(rows.row(0).is_none());
    ui.select_table_row(0, 600).unwrap();
    assert_eq!(ui.value("selected"), Some(600));
    ui.sort_table(0, "pages").unwrap();
    let (_, rows) = ui.table(0).unwrap();
    assert_eq!(rows.position(600), Some(1));
    assert_eq!(rows.id_at(0), Some(300));
    ui.sort_table(0, "pages").unwrap();
    assert_eq!(ui.table(0).unwrap().1.position(600), Some(99001));
    ui.set_text("filter", "BOOK 000200").unwrap();
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(600));
    assert_eq!(ui.value("matches"), Some(1));
    assert!(ui.select_table_row(0, 3).is_err());
    ui.reload(BOOKS).unwrap();
    assert_eq!(ui.value("matches"), Some(1));
    assert_eq!(ui.table(0).unwrap().1.position(600), Some(0));
    ui.set_text("filter", "").unwrap();
    ui.scroll_table(0, 100).unwrap();
    ui.select_table_row(0, 600).unwrap();
    assert_eq!(ui.table(0).unwrap().1.position(600), Some(199));
    let revision = ui.revision();
    let first = ui.table(0).unwrap().0.first;
    dir.db()
        .execute("UPDATE records SET f1_title='Changed' WHERE id=3", [])
        .unwrap();
    for index in first..first + 2 {
        let resident_id = ui.table_id_at(0, index).unwrap();
        assert!(ui.select_table_row(0, resident_id).is_err());
    }
    assert!(ui.scroll_table(0, 2).is_err());
    assert!(ui.set_text("filter", "Changed").is_err());
    assert!(ui.sort_table(0, "pages").is_err());
    assert!(ui.reload(BOOKS).is_err());
    assert_eq!(ui.revision(), revision);
    assert_eq!(ui.text("filter"), Some(""));
    assert_eq!(ui.table(0).unwrap().0.first, first);
    assert_eq!(ui.table(0).unwrap().0.sort, None);
    assert_eq!(ui.value("matches"), Some(100000));
    assert!(Runtime::load_in(BOOKS, &dir.0).is_err());
}

#[test]
fn sqlite_projection_filters_are_unicode_literal_and_stably_sorted() {
    let data = r#"RSH24 1 Projects
V groups Group id:number,name:string
V items Item id:number,parent:number,title:string
G selected 0
Q filter ""
M projects groups,items items.parent=groups
B matches count items filter label:parent:groups:name - all
N G items filter label:parent:groups:name label asc|selected 2|label 1 Project|title 2 Title
S 1:0:0"#;
    let temp = Temp::new("model", data);
    let db = Connection::open(temp.0.join("projects/app.model.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO c0_groups VALUES(1,0,0,'ÉCOLE'),(2,1,0,'台北');
        INSERT INTO c1_items VALUES(31,0,1,2,'One'),(90,1,0,1,'Two'),(22,2,0,2,'100%_');
        UPDATE metadata SET last_id=90;",
    )
    .unwrap();
    let mut ui = Runtime::load_in(data, &temp.0).unwrap();
    let (_, rows) = ui.table(0).unwrap();
    assert_eq!(rows.id_at(0), Some(90));
    assert_eq!(rows.field(0, "label"), Some(&Field::Text("ÉCOLE".into())));
    assert!(!rows.record(0).unwrap().contains_key("label"));
    ui.sort_table(0, "label").unwrap();
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(31));
    assert_eq!(ui.table(0).unwrap().1.id_at(1), Some(22));
    for (filter, count) in [
        ("台北", 2),
        ("école", 1),
        ("%_", 1),
        ("  ONE 台北  ", 1),
        ("' OR 1=1 --", 0),
        ("", 3),
    ] {
        ui.set_text("filter", filter).unwrap();
        assert_eq!(ui.value("matches"), Some(count));
        assert_eq!(ui.table(0).unwrap().1.len(), count as usize);
    }
}

#[test]
fn malformed_later_page_never_replaces_the_previous_window() {
    let data = BOOKS.replace("selected 8", "selected 1");
    let temp = Temp::new("bad", &data);
    temp.db()
        .execute_batch(
            "INSERT INTO records VALUES(1,0,0,8,'Ok'),(2,1,0,9,'bad'||char(10));
        UPDATE metadata SET last_id=2;",
        )
        .unwrap();
    let mut ui = Runtime::load_in(&data, &temp.0).unwrap();
    assert!(ui.scroll_table(0, 1).is_err());
    assert!(ui.select_table_row(0, 2).is_err());
    assert_eq!(ui.value("selected"), Some(0));
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(1));
}

#[test]
fn cursor_navigation_matches_full_order_across_ties_filters_and_reversals() {
    let data = BOOKS
        .replace("selected 8", "selected 5")
        .replace("|title 4 Title", "|id 1 ID|title 4 Title");
    let temp = Temp::new("cursor", &data);
    let db = temp.db();
    db.execute_batch(
        "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<149)
        INSERT INTO records SELECT (150-x)*3,x-1,x%2,x%4,
            CASE x%3 WHEN 0 THEN '台中 23' WHEN 1 THEN '台北 23' ELSE 'École' END FROM n;
        UPDATE metadata SET last_id=447;
        CREATE INDEX page_order ON records(f0_pages,position);
        CREATE INDEX title_order ON records(f1_title,position);",
    )
    .unwrap();
    let mut ui = Runtime::load_in(&data, &temp.0).unwrap();
    for (field, key) in [("pages", "f0_pages"), ("title", "f1_title"), ("id", "id")] {
        for direction in ["ASC", "DESC", ""] {
            ui.sort_table(0, field).unwrap();
            let order = if direction.is_empty() {
                "position".to_owned()
            } else {
                format!("{key} {direction},position")
            };
            for term in ["台", "", "23"] {
                ui.set_text("filter", term).unwrap();
                let expected = db
                    .prepare(&format!(
                        "SELECT id FROM records WHERE instr(f1_title, ?1)>0 ORDER BY {order}"
                    ))
                    .unwrap()
                    .query_map([term], |r| r.get::<_, i64>(0).map(|id| id as u64))
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap();
                assert_eq!(ui.table(0).unwrap().1.len(), expected.len());
                ui.scroll_table(0, isize::MIN).unwrap();
                for delta in [
                    1, 5, 2, 5, -3, -5, 41, 4, -1, -5, 32, 5, -4, -1, 1000, -1, -5, -3, -1000,
                ] {
                    ui.scroll_table(0, delta).unwrap();
                    let (_, view) = ui.table(0).unwrap();
                    let range = view.resident_range();
                    assert_eq!(range.len(), 5);
                    for (i, &id) in expected
                        .iter()
                        .enumerate()
                        .take(range.end + 1)
                        .skip(range.start.saturating_sub(1))
                    {
                        assert_eq!(ui.table_id_at(0, i).unwrap(), id, "{order} {term} {i}");
                    }
                }
                for i in [expected.len() - 1, expected.len() - 6, 31, 32, 27, 26, 1, 0] {
                    assert_eq!(ui.select_table_index(0, i).unwrap(), expected[i]);
                    assert_eq!(ui.value("selected"), Some(expected[i] as i64));
                    assert_eq!(ui.table(0).unwrap().1.position(expected[i]), Some(i));
                }
                assert!(ui.select_table_index(0, expected.len()).is_err());
            }
        }
    }
}

#[test]
fn index_selection_publishes_all_linked_tables_or_keeps_the_old_frame() {
    let data = BOOKS.replace("selected 8", "selected 1").replace(
        "N L {matches}",
        "N G books - - pages desc|selected 2|pages 1 Pages",
    );
    let temp = Temp::new("linked", &data);
    temp.db()
        .execute_batch(
            "INSERT INTO records VALUES(11,0,0,8,'A'),(22,1,0,7,'B'),
         (33,2,0,6,'bad'||char(10)),(44,3,0,5,'D'),(55,4,0,4,'E');
         UPDATE metadata SET last_id=55;",
        )
        .unwrap();
    let mut ui = Runtime::load_in(&data, &temp.0).unwrap();
    let version = ui.revision();
    // Row 44 is well formed. Its neighboring row in the second view is not.
    assert!(ui.select_table_index(0, 3).is_err());
    assert_eq!(ui.revision(), version);
    assert_eq!(ui.value("selected"), Some(0));
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(11));
    assert_eq!(ui.table(1).unwrap().1.id_at(1), Some(22));
    assert_eq!(ui.select_table_index(0, 4).unwrap(), 55);
    assert_eq!(ui.table(1).unwrap().1.id_at(4), Some(55));
    assert_eq!(ui.value("selected"), Some(55));
}

fn finish_filters(ui: &mut Runtime) -> Result<(), &'static str> {
    use std::time::{Duration, Instant};
    let stop = Instant::now() + Duration::from_secs(8);
    while ui.filters_pending() {
        assert!(Instant::now() < stop, "filter did not settle");
        ui.poll_filters()?;
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

#[test]
fn background_search_preserves_old_results_until_a_complete_current_reply() {
    let data = BOOKS.replace("N L {matches}", "N I filter");
    let temp = Temp::new("async", &data);
    temp.db()
        .execute_batch(
            "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<100000)
        INSERT INTO records SELECT x,x-1,x%2,100001-x,
          CASE WHEN x<=22 THEN '台北' ELSE 'École' END FROM n;
        UPDATE metadata SET last_id=100000;
        CREATE INDEX book_pages ON records(f0_pages,position);",
        )
        .unwrap();
    let mut ui = Runtime::load_in(&data, &temp.0).unwrap();
    ui.edit_deferred(1, "école").unwrap();
    assert!(ui.filters_pending());
    assert_eq!(ui.text("filter"), Some(""));
    assert_eq!(ui.input_text("filter"), Some("école"));
    assert_eq!(ui.value("matches"), Some(100000));
    std::thread::sleep(std::time::Duration::from_millis(130));
    assert!(!ui.poll_filters().unwrap());
    ui.edit_deferred(1, "台北").unwrap();
    assert!(ui.edit_deferred(1, "bad\n").is_err());
    assert_eq!(ui.input_text("filter"), Some("台北"));
    assert_eq!(ui.table(0).unwrap().1.len(), 100000);
    std::thread::sleep(std::time::Duration::from_millis(130));
    ui.poll_filters().unwrap();
    ui.sort_table(0, "pages").unwrap();
    ui.select_table_row(0, 3).unwrap();
    let revision = ui.revision();
    finish_filters(&mut ui).unwrap();
    assert_eq!(ui.revision(), revision + 1);
    assert_eq!(ui.text("filter"), Some("台北"));
    assert_eq!(ui.value("matches"), Some(22));
    assert_eq!(ui.value("read"), Some(11));
    assert_eq!(ui.table(0).unwrap().1.position(3), Some(19));
    assert_eq!(ui.table(0).unwrap().1.resident_range().len(), 8);
    ui.edit_deferred(1, "again").unwrap();
    ui.edit_deferred(1, "台北").unwrap();
    assert!(!ui.filters_pending());
    ui.edit_deferred(1, "again").unwrap();
    ui.edit(1, "台北").unwrap();
    assert!(!ui.filters_pending());
    assert_eq!(ui.input_text("filter"), Some("台北"));
}

#[test]
fn background_read_errors_restore_the_committed_input_and_all_rows() {
    let data = BOOKS
        .replace("N L {matches}", "N I filter")
        .replace("selected 8", "selected 1");
    let temp = Temp::new("async-error", &data);
    temp.db()
        .execute_batch(
            "INSERT INTO records VALUES (1,0,0,5,'One'),(2,1,1,6,'bad'||char(10));
         UPDATE metadata SET last_id=2;",
        )
        .unwrap();
    let mut ui = Runtime::load_in(&data, &temp.0).unwrap();
    let revision = ui.revision();
    ui.edit_deferred(1, "bad").unwrap();
    assert!(finish_filters(&mut ui).is_err());
    assert!(!ui.filters_pending());
    assert_eq!(ui.input_text("filter"), Some(""));
    assert_eq!(ui.revision(), revision);
    assert_eq!(ui.value("matches"), Some(2));
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(1));
    ui.edit_deferred(1, "One").unwrap();
    finish_filters(&mut ui).unwrap();
    assert_eq!(ui.value("matches"), Some(1));
    ui.edit_deferred(1, "changed").unwrap();
    temp.db()
        .execute("UPDATE records SET f1_title='changed' WHERE id=1", [])
        .unwrap();
    assert!(finish_filters(&mut ui).is_err());
    assert_eq!(ui.text("filter"), Some("One"));
    assert_eq!(ui.input_text("filter"), Some("One"));
    assert_eq!(ui.value("matches"), Some(1));
}

#[test]
fn deferred_filters_commit_related_tables_and_counts_in_one_revision() {
    let data = r#"RSH24 1 Linked
V groups Group id:number,name:string
V items Item id:number,parent:number,title:string
G selected 0
Q project ""
Q title ""
M projects groups,items items.parent=groups
B projectsFound count items project label:parent:groups:name - all
B titlesFound count items title - - all
N I project
N I title
N G items project label:parent:groups:name label asc|selected 2|label 1 Project|title 2 Title
N G items title|selected 2|title 2 Title
S 1:0:0 2:0:1 3:0:2 4:0:3"#;
    let temp = Temp::new("related-filters", data);
    let db = Connection::open(temp.0.join("projects/app.model.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO c0_groups VALUES(1,0,0,'École'),(2,1,0,'台北');
         INSERT INTO c1_items VALUES(31,0,1,2,'One'),(90,1,0,1,'Two'),(22,2,0,2,'Two');
         UPDATE metadata SET last_id=90;",
    )
    .unwrap();
    let indexed = fts_available();
    if indexed {
        assert_eq!(Runtime::rebuild_search_indexes(data, &temp.0).unwrap(), 5);
    }
    let mut ui = Runtime::load_in(data, &temp.0).unwrap();
    let version = ui.revision();
    ui.edit_deferred(0, "台").unwrap();
    ui.edit_deferred(1, "Two").unwrap();
    ui.edit_deferred(0, "ÉCOLE").unwrap();
    assert_eq!(ui.value("projectsFound"), Some(3));
    assert_eq!(ui.value("titlesFound"), Some(3));
    finish_filters(&mut ui).unwrap();
    assert_eq!(ui.revision(), version + 1);
    assert_eq!(ui.value("projectsFound"), Some(1));
    assert_eq!(ui.value("titlesFound"), Some(2));
    assert_eq!(ui.table(2).unwrap().1.id_at(0), Some(90));
    assert_eq!(
        ui.table(2).unwrap().1.field(0, "label"),
        Some(&Field::Text("École".into()))
    );
    assert_eq!(ui.table(3).unwrap().1.id_at(1), Some(22));
    assert!(!ui.table(2).unwrap().1.uses_fts5());
    assert_eq!(ui.table(3).unwrap().1.uses_fts5(), indexed);
    if indexed {
        drop(ui);
        db.execute("UPDATE c0_groups SET f0_name='Library' WHERE id=1", [])
            .unwrap();
        let mut ui = Runtime::load_in(data, &temp.0).unwrap();
        assert!(ui.start_search_rebuild().unwrap());
        // Only the two groups need repair. The three items stay indexed.
        assert_eq!(finish_rebuild(&mut ui).unwrap(), 2);
        ui.edit_deferred(0, "Library").unwrap();
        ui.edit_deferred(1, "Two").unwrap();
        finish_filters(&mut ui).unwrap();
        assert_eq!(ui.value("projectsFound"), Some(1));
        assert_eq!(ui.table(2).unwrap().1.id_at(0), Some(90));
        assert!(ui.table(3).unwrap().1.uses_fts5());
        assert!(!ui.start_search_rebuild().unwrap());
    }
}

fn fts_available() -> bool {
    Connection::open_in_memory()
        .unwrap()
        .execute_batch(
            "CREATE VIRTUAL TABLE probe USING fts5(body, tokenize='trigram case_sensitive 1')",
        )
        .is_ok()
}

#[test]
fn trigram_matches_literal_search_in_multiple_languages_and_both_directions() {
    if !fts_available() {
        return;
    }
    let data = BOOKS
        .replace("selected 8", "selected 2")
        .replace("N L {matches}", "N I filter");
    let dir = Temp::new("trigram", &data);
    let titles = [
        "臺北市立圖書館",
        "台北市立圖書館",
        "北京市图书馆",
        "東京の図書館",
        "東京都立図書館",
        "서울도서관",
        "국립중앙도서관",
        "테스트",
        "서울圖書館",
        "ÉCOLE ＡＢＣ",
        "İSTANBUL",
        "A \"test\" OR value",
        "100%_x + *",
        "👩‍💻 Rust 123",
        "Rust 123",
        "RUST 123",
        "rust 123",
        "rust 123",
        "rust 123",
        "rust 123",
        "rust 123",
    ];
    let db = dir.db();
    for (pos, title) in titles.iter().enumerate() {
        db.execute(
            "INSERT INTO records VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![
                200 - pos as i64 * 3,
                pos as i64,
                (pos % 2) as i64,
                (pos % 3) as i64,
                title
            ],
        )
        .unwrap();
    }
    db.execute("UPDATE metadata SET last_id=200", []).unwrap();
    let queries = [
        "圖書館",
        "图书馆",
        "臺北市",
        "東京都",
        "図書館",
        "도서관",
        "테스트",
        "台北",
        "東",
        "  École ",
        "ＡＢＣ",
        "i\u{307}s",
        "\"test\"",
        " OR value",
        "%_x",
        "+ *",
        "👩‍💻",
        "123",
        "rust 123",
        "字不存在",
        "a\" OR *",
        "",
    ];
    let collect = |indexed| {
        let mut ui = Runtime::load_in(&data, &dir.0).unwrap();
        let mut results = Vec::new();
        for _ in 0..3 {
            ui.sort_table(0, "pages").unwrap();
            for term in queries {
                ui.set_text("filter", term).unwrap();
                let view = ui.table(0).unwrap().1;
                assert_eq!(
                    view.uses_fts5(),
                    indexed && term.trim().to_lowercase().chars().count() >= 3,
                    "{term}"
                );
                let ids: Vec<_> = (0..view.len())
                    .map(|i| ui.table_id_at(0, i).unwrap())
                    .collect();
                if let Some(&last) = ids.last() {
                    ui.select_table_row(0, last).unwrap();
                    assert_eq!(ui.table(0).unwrap().1.position(last), Some(ids.len() - 1));
                }
                results.push((ids, ui.value("matches"), ui.value("read")));
            }
        }
        results
    };
    let expected = collect(false);
    assert_eq!(
        Runtime::rebuild_search_indexes(&data, &dir.0).unwrap(),
        titles.len()
    );
    assert_eq!(collect(true), expected);
    let mut ui = Runtime::load_in(&data, &dir.0).unwrap();
    ui.edit_deferred(1, "도서관").unwrap();
    finish_filters(&mut ui).unwrap();
    assert!(ui.table(0).unwrap().1.uses_fts5());
    assert_eq!(ui.value("matches"), Some(2));
    assert!(Runtime::rebuild_search_indexes(&data, &dir.0).is_err());
}

#[test]
fn fts_invalidates_on_writes_and_rebuilds_without_duplicate_hits() {
    if !fts_available() {
        return;
    }
    let dir = Temp::new("reindex", BOOKS);
    let db = dir.db();
    db.execute_batch(
        "INSERT INTO records VALUES(1,0,0,10,'Original'); UPDATE metadata SET last_id=2;",
    )
    .unwrap();
    for (cmd, expected) in [
        ("UPDATE records SET f1_title='Revised' WHERE id=1", 1),
        ("INSERT INTO records VALUES(2,1,1,12,'Revised')", 2),
        ("DELETE FROM records WHERE id=2", 1),
    ] {
        Runtime::rebuild_search_indexes(BOOKS, &dir.0).unwrap();
        db.execute(cmd, []).unwrap();
        for indexed in [false, true] {
            if indexed {
                Runtime::rebuild_search_indexes(BOOKS, &dir.0).unwrap();
            }
            let mut ui = Runtime::load_in(BOOKS, &dir.0).unwrap();
            ui.set_text("filter", "REVISED").unwrap();
            assert_eq!(ui.table(0).unwrap().1.uses_fts5(), indexed);
            assert_eq!(ui.value("matches"), Some(expected));
            ui.set_text("filter", "original").unwrap();
            assert_eq!(ui.value("matches"), Some(0));
        }
    }
}

#[test]
fn failed_rebuild_rolls_back_and_preserves_a_working_index() {
    if !fts_available() {
        return;
    }
    let dir = Temp::new("fts-rollback", BOOKS);
    let db = dir.db();
    db.execute_batch(
        "INSERT INTO records VALUES(1,0,0,1,'東京の本'); UPDATE metadata SET last_id=1;",
    )
    .unwrap();
    Runtime::rebuild_search_indexes(BOOKS, &dir.0).unwrap();
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON rsh_fts_ready
        BEGIN SELECT RAISE(ABORT, 'stop'); END;",
    )
    .unwrap();
    assert!(Runtime::rebuild_search_indexes(BOOKS, &dir.0).is_err());
    let mut ui = Runtime::load_in(BOOKS, &dir.0).unwrap();
    ui.set_text("filter", "東京の本").unwrap();
    assert!(ui.table(0).unwrap().1.uses_fts5());
    assert_eq!(ui.value("matches"), Some(1));
}

fn finish_rebuild(ui: &mut Runtime) -> Result<usize, &'static str> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        if let Some(count) = ui.poll_search_rebuild()? {
            return Ok(count);
        }
        assert!(ui.search_rebuild_pending());
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn stale_index_rebuild_keeps_scans_and_pending_edits_available() {
    if !fts_available() {
        return;
    }
    let data = BOOKS.replace("N L {matches}", "N I filter");
    let dir = Temp::new("repair", &data);
    let db = dir.db();
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<10000)
        INSERT INTO records SELECT i,i-1,0,i,printf('Rust %06d',i) FROM n;
        UPDATE metadata SET last_id=10000;",
    )
    .unwrap();
    let mut ui = Runtime::load_in(&data, &dir.0).unwrap();
    assert!(!ui.start_search_rebuild().unwrap());
    drop(ui);
    Runtime::rebuild_search_indexes(&data, &dir.0).unwrap();
    db.execute("UPDATE records SET f1_title='外部更新' WHERE id=22", [])
        .unwrap();
    let mut ui = Runtime::load_in(&data, &dir.0).unwrap();
    assert!(ui.start_search_rebuild().unwrap());
    assert!(!ui.start_search_rebuild().unwrap());
    ui.set_text("filter", "外部更新").unwrap();
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(22));
    assert!(!ui.table(0).unwrap().1.uses_fts5());
    ui.select_table_row(0, 22).unwrap();
    ui.edit_deferred(1, "Rust").unwrap();
    assert_eq!(finish_rebuild(&mut ui).unwrap(), 10000);
    assert_eq!(ui.text("filter"), Some("外部更新"));
    assert_eq!(ui.value("selected"), Some(22));
    finish_filters(&mut ui).unwrap();
    assert_eq!(ui.value("matches"), Some(9999));
    assert!(ui.table(0).unwrap().1.uses_fts5());
    ui.set_text("filter", "外部更新").unwrap();
    assert!(ui.table(0).unwrap().1.uses_fts5());
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(22));
    assert!(!ui.start_search_rebuild().unwrap());
    drop(ui);
    let mut reopened = Runtime::load_in(&data, &dir.0).unwrap();
    assert!(!reopened.start_search_rebuild().unwrap());
}

#[test]
fn background_rebuild_never_accepts_an_external_commit_before_handoff() {
    if !fts_available() {
        return;
    }
    let dir = Temp::new("repair-conflict", BOOKS);
    Runtime::rebuild_search_indexes(BOOKS, &dir.0).unwrap();
    let db = dir.db();
    db.execute_batch(
        "INSERT INTO records VALUES(1,0,0,5,'Before'); UPDATE metadata SET last_id=1;",
    )
    .unwrap();
    let mut ui = Runtime::load_in(BOOKS, &dir.0).unwrap();
    assert!(ui.start_search_rebuild().unwrap());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while db
        .query_row("SELECT count(*) FROM rsh_fts_ready", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap()
        == 0
    {
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // The writer has committed but the UI has not adopted the new version yet.
    db.execute("UPDATE records SET f1_title='After' WHERE id=1", [])
        .unwrap();
    let revision = ui.revision();
    assert!(finish_rebuild(&mut ui).is_err());
    assert!(!ui.search_rebuild_pending());
    assert!(ui.set_text("filter", "After").is_err());
    assert_eq!(ui.revision(), revision);
    assert_eq!(
        ui.table(0).unwrap().1.field(0, "title"),
        Some(&Field::Text("Before".into()))
    );
}

#[test]
fn aborted_repair_keeps_the_scan_path_and_releases_the_lock() {
    if !fts_available() {
        return;
    }
    let dir = Temp::new("repair-error", BOOKS);
    Runtime::rebuild_search_indexes(BOOKS, &dir.0).unwrap();
    let db = dir.db();
    db.execute_batch(
        "INSERT INTO records VALUES(1,0,0,5,'Still searchable'); UPDATE metadata SET last_id=1;
        CREATE TRIGGER fail BEFORE INSERT ON rsh_fts_ready BEGIN SELECT RAISE(ABORT,'fail'); END;",
    )
    .unwrap();
    let mut ui = Runtime::load_in(BOOKS, &dir.0).unwrap();
    assert!(ui.start_search_rebuild().unwrap());
    assert!(finish_rebuild(&mut ui).is_err());
    ui.set_text("filter", "still").unwrap();
    assert_eq!(ui.value("matches"), Some(1));
    assert!(!ui.table(0).unwrap().1.uses_fts5());
    assert!(ui.start_search_rebuild().unwrap());
    drop(ui);
    Runtime::load_in(BOOKS, &dir.0).unwrap();
}

#[test]
fn cell_writes_follow_ids_through_sort_filter_and_reopen() {
    let data = BOOKS
        .replace("title 4", "title! 4")
        .replace("pages 1", "pages! 1");
    let dir = Temp::new("cells", &data);
    let db = dir.db();
    db.execute_batch(
        "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<100000)
         INSERT INTO records SELECT x*3,x-1,x%2,x,printf('Book %06d',x) FROM n;
         UPDATE metadata SET last_id=300000;
         CREATE INDEX book_pages ON records(f0_pages, position);",
    )
    .unwrap();
    let indexed = fts_available();
    if indexed {
        Runtime::rebuild_search_indexes(&data, &dir.0).unwrap();
    }
    let open = || Runtime::load_with_list_limit(&data, Some(&dir.0), 1).unwrap();
    let mut ui = open();
    ui.sort_table(0, "pages").unwrap();
    let revision = ui.revision();
    for (id, key, value) in [
        (300000, "title", "hidden"),
        (3, "id", "2"),
        (3, "pages", "1.5"),
        (3, "pages", "9223372036854775808"),
        (3, "title", "multi\nline"),
        (3, "title", &"書".repeat(171)),
    ] {
        assert!(ui.edit_table_cell(0, id, key, value).is_err());
    }
    assert_eq!(ui.revision(), revision);
    ui.edit_table_cell(0, 3, "pages", "100001").unwrap();
    let rows = ui.table(0).unwrap().1;
    assert_eq!(rows.resident_range(), 99992..100000);
    assert_eq!(rows.id_at(99999), Some(3));
    assert_eq!(ui.value("selected"), Some(3));
    ui.set_text("filter", "Book 000001").unwrap();
    assert_eq!(ui.value("read"), Some(1));
    ui.edit_table_cell(0, 3, "title", "Editing '台北圖書館'")
        .unwrap();
    assert_eq!(ui.value("matches"), Some(0));
    assert_eq!(ui.value("read"), Some(0));
    assert_eq!(ui.value("selected"), Some(3));
    assert!(ui.table(0).unwrap().1.is_empty());
    drop(ui);
    let mut ui = open();
    ui.set_text("filter", "台北圖").unwrap();
    let rows = ui.table(0).unwrap().1;
    assert_eq!(rows.id_at(0), Some(3));
    assert_eq!(rows.field(0, "pages"), Some(&Field::Number(100001)));
    assert_eq!(rows.uses_fts5(), indexed);
    assert!(!ui.start_search_rebuild().unwrap());
    db.execute("UPDATE records SET f1_title='External' WHERE id=3", [])
        .unwrap();
    assert!(ui.edit_table_cell(0, 3, "title", "Overwrite").is_err());
    assert_eq!(
        db.query_row("SELECT f1_title FROM records WHERE id=3", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "External"
    );
}

#[test]
fn editing_stages_related_tables_and_rolls_back_deferred_constraints() {
    let data = r#"RSH24 1 Projects
V groups Group id:number,name:string
V items Item id:number,parent:number,title:string
G group 0
G item 0
Q term "Studio"
M projects groups,items items.parent=groups
B matches count items term label:parent:groups:name - all
N G groups -|group 1|name! 1 Name
N G items term label:parent:groups:name label asc|item 2|label 1 Project|parent! 1 Parent|title 2 Title
S 1:0:0 2:0:1"#;
    assert!(Runtime::load(&data.replace("label 1", "label! 1")).is_err());
    let temp = Temp::new("related-cells", data);
    let db = Connection::open(temp.0.join("projects/app.model.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO c0_groups VALUES(1,0,0,'Studio'),(2,1,0,'Office');
        INSERT INTO c1_items VALUES(31,0,1,2,'One'),(90,1,0,1,'Two');
        UPDATE metadata SET last_id=90;",
    )
    .unwrap();
    let mut ui = Runtime::load_in(data, &temp.0).unwrap();
    let revision = ui.revision();
    assert!(ui.edit_table_cell(1, 90, "title", "Hidden").is_err());
    assert!(ui.edit_table_cell(1, 90, "parent", "999").is_err());
    assert_eq!(ui.revision(), revision);
    assert_eq!(ui.value("item"), Some(0));
    assert_eq!(ui.value("matches"), Some(1));
    assert_eq!(ui.table(1).unwrap().1.id_at(0), Some(90));
    assert_eq!(
        db.query_row("SELECT f0_parent FROM c1_items WHERE id=90", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    ui.scroll_table(0, 1).unwrap();
    ui.edit_table_cell(0, 2, "name", "Studio 2").unwrap();
    assert_eq!(ui.value("matches"), Some(2));
    assert_eq!(
        ui.table(1).unwrap().1.field(1, "label"),
        Some(&Field::Text("Studio 2".into()))
    );
    // Editing a child must not jump the parent table back to its selection.
    ui.scroll_table(0, -1).unwrap();
    ui.edit_table_cell(1, 90, "parent", "2").unwrap();
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(1));
    assert_eq!(ui.table(1).unwrap().1.id_at(0), Some(31));
    assert_eq!(ui.value("item"), Some(90));
}

#[test]
fn malformed_new_window_aborts_the_row_and_index_write() {
    let data = BOOKS
        .replace("title 4", "title! 4")
        .replace("selected 8", "selected 1");
    let dir = Temp::new("bad-cell", &data);
    let db = dir.db();
    db.execute_batch(
        "INSERT INTO records VALUES(1,0,0,1,'Alpha'),(2,1,0,2,'Alpha'||char(10));
        UPDATE metadata SET last_id=2;",
    )
    .unwrap();
    if fts_available() {
        Runtime::rebuild_search_indexes(&data, &dir.0).unwrap();
    }
    let mut ui = Runtime::load_in(&data, &dir.0).unwrap();
    ui.set_text("filter", "Alpha").unwrap();
    let revision = ui.revision();
    assert!(ui.edit_table_cell(0, 1, "title", "Beta").is_err());
    assert_eq!(ui.revision(), revision);
    assert_eq!(ui.value("matches"), Some(2));
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(1));
    assert_eq!(
        db.query_row("SELECT f1_title FROM records WHERE id=1", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Alpha"
    );
    ui.set_text("filter", "Beta").unwrap();
    assert_eq!(ui.value("matches"), Some(0));
    assert_eq!(ui.table(0).unwrap().1.uses_fts5(), fts_available());
}

#[test]
fn edited_rows_use_the_repaired_index_after_background_handoff() {
    if !fts_available() {
        return;
    }
    let data = BOOKS.replace("title 4", "title! 4");
    let dir = Temp::new("repaired-cell", &data);
    Runtime::rebuild_search_indexes(&data, &dir.0).unwrap();
    dir.db()
        .execute_batch(
            "INSERT INTO records VALUES(11,0,0,1,'Before'); UPDATE metadata SET last_id=11;",
        )
        .unwrap();
    let mut ui = Runtime::load_in(&data, &dir.0).unwrap();
    assert!(ui.start_search_rebuild().unwrap());
    assert!(ui.edit_table_cell(0, 11, "title", "During").is_err());
    assert_eq!(finish_rebuild(&mut ui).unwrap(), 1);
    ui.edit_table_cell(0, 11, "title", "After").unwrap();
    ui.set_text("filter", "After").unwrap();
    assert_eq!(ui.value("matches"), Some(1));
    assert!(ui.table(0).unwrap().1.uses_fts5());
    ui.set_text("filter", "Before").unwrap();
    assert_eq!(ui.value("matches"), Some(0));
}

const EDITABLE: &str = r#"RSH24 1 Batch
V books Book id:number,title:string,pages:number
Q filter ""
G selected 0
P books library
B matches count books filter - - all
N G books filter|selected 2|id 1 ID|title!required,maxLength=8 3 Title|pages!min=1,max=500 1 Pages
N L {matches}
S 1:0:0 2:0:1"#;

fn batch_store(label: &str) -> Temp {
    let dir = Temp::new(label, EDITABLE);
    dir.db().execute_batch(
        "INSERT INTO records VALUES(31,0,1,35,'Old One'),(90,1,0,20,'Old Two'),(22,2,0,80,'Other');
        UPDATE metadata SET last_id=90;",
    ).unwrap();
    if fts_available() {
        Runtime::rebuild_search_indexes(EDITABLE, &dir.0).unwrap();
    }
    dir
}

#[test]
fn paste_uses_the_original_order_and_replays_hidden_rows_as_one_commit() {
    let dir = batch_store("paste");
    let mut ui = Runtime::load_in(EDITABLE, &dir.0).unwrap();
    ui.sort_table(0, "pages").unwrap();
    ui.set_text("filter", "Old").unwrap();
    let revision = ui.revision();
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(90));
    ui.paste_table_cells(0, 90, "New Two\t500\r\nNew One\t1\r\n")
        .unwrap();
    assert_eq!(ui.revision(), revision + 1);
    assert_eq!(ui.value("matches"), Some(0));
    assert_eq!(ui.value("selected"), Some(90));
    assert!(ui.undo_table_edit().unwrap());
    assert_eq!(ui.revision(), revision + 2);
    assert_eq!(ui.value("matches"), Some(2));
    assert_eq!(ui.table(0).unwrap().1.uses_fts5(), fts_available());
    assert!(!ui.undo_table_edit().unwrap());
    ui.set_text("filter", "Other").unwrap();
    assert!(ui.redo_table_edit().unwrap());
    assert_eq!(ui.table(0).unwrap().1.id_at(0), Some(22));
    drop(ui);
    let mut ui = Runtime::load_in(EDITABLE, &dir.0).unwrap();
    assert!(!ui.undo_table_edit().unwrap());
    ui.set_text("filter", "New").unwrap();
    ui.sort_table(0, "pages").unwrap();
    let rows = ui.table(0).unwrap().1;
    assert_eq!(rows.uses_fts5(), fts_available());
    assert_eq!(rows.id_at(0), Some(31));
    assert_eq!(rows.field(0, "pages"), Some(&Field::Number(1)));
    assert_eq!(rows.field(0, "title"), Some(&Field::Text("New One".into())));
    assert_eq!(rows.id_at(1), Some(90));
    assert_eq!(rows.field(1, "pages"), Some(&Field::Number(500)));
    assert_eq!(rows.field(1, "title"), Some(&Field::Text("New Two".into())));
}

#[test]
fn invalid_batches_and_noops_preserve_the_redo_branch() {
    let dir = batch_store("rules");
    let mut ui = Runtime::load_in(EDITABLE, &dir.0).unwrap();
    ui.edit_table_cell(0, 31, "title", "東京圖書館📚日本")
        .unwrap();
    assert!(ui.undo_table_edit().unwrap());
    let revision = ui.revision();
    for text in [
        "",
        "Okay\t10\nBad\t0",
        "A\t501",
        "A\t2.5",
        " \u{3000}",
        "12345678書",
        "ok\t1\textra",
        "one\ntwo\nthree",
        "one\t2\ntwo",
    ] {
        assert!(ui.paste_table_cells(0, 31, text).is_err(), "{text:?}");
    }
    let err = ui
        .paste_table_cells(0, 31, "Good\t12\nBad\t501")
        .unwrap_err();
    assert_eq!(err.row, Some(90));
    assert_eq!(err.field.as_deref(), Some("pages"));
    assert!(err.to_string().contains("1 to 500"));
    assert!(ui.paste_table_cells(0, 90, "a\nb").is_err());
    assert!(
        ui.edit_table_cells(0, &[(31, "pages", "10"), (31, "pages", "11")])
            .is_err()
    );
    assert!(
        ui.edit_table_cells(0, &[(31, "pages", "10"), (90, "id", "11")])
            .is_err()
    );
    assert!(
        ui.edit_table_cells(0, &[(31, "title", "Fine"), (22, "pages", "200")])
            .is_err()
    );
    ui.edit_table_cell(0, 31, "pages", "035").unwrap();
    assert_eq!(ui.revision(), revision);
    assert!(ui.redo_table_edit().unwrap());
    assert!(ui.undo_table_edit().unwrap());
    ui.edit_table_cells(0, &[(31, "pages", "50"), (90, "title", "Other")])
        .unwrap();
    assert!(!ui.redo_table_edit().unwrap());
    ui.reload(EDITABLE).unwrap();
    assert!(!ui.undo_table_edit().unwrap());
}

#[test]
fn failed_sql_and_external_writes_do_not_advance_batch_history() {
    let dir = batch_store("batch-rollback");
    let db = dir.db();
    db.execute_batch(
        "CREATE TRIGGER reject BEFORE UPDATE ON records WHEN new.f0_pages=99
        BEGIN SELECT RAISE(ABORT,'blocked'); END;",
    )
    .unwrap();
    let mut ui = Runtime::load_in(EDITABLE, &dir.0).unwrap();
    let revision = ui.revision();
    assert!(
        ui.paste_table_cells(0, 31, "New One\t33\nNew Two\t99")
            .is_err()
    );
    assert_eq!(ui.revision(), revision);
    assert!(!ui.undo_table_edit().unwrap());
    ui.set_text("filter", "Old").unwrap();
    assert_eq!(ui.value("matches"), Some(2));
    assert_eq!(
        ui.table(0).unwrap().1.field(0, "pages"),
        Some(&Field::Number(35))
    );
    ui.paste_table_cells(0, 31, "New One\t33\nNew Two\t98")
        .unwrap();
    db.execute("UPDATE records SET f1_title='External' WHERE id=90", [])
        .unwrap();
    let revision = ui.revision();
    for _ in 0..2 {
        assert!(ui.undo_table_edit().is_err());
        assert!(!ui.redo_table_edit().unwrap());
    }
    assert_eq!(ui.revision(), revision);
    assert_eq!(
        db.query_row("SELECT f1_title FROM records WHERE id=31", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "New One"
    );
}

#[test]
fn table_history_is_bounded_and_distinct_from_the_active_page() {
    let dir = batch_store("history");
    let mut ui = Runtime::load_in(EDITABLE, &dir.0).unwrap();
    for n in 1..=34 {
        ui.edit_table_cell(0, 31, "pages", &n.to_string()).unwrap();
    }
    ui.scroll_table(0, 1).unwrap();
    assert!(ui.table(0).unwrap().1.position(31).is_none());
    for _ in 0..32 {
        assert!(ui.undo_table_edit().unwrap());
    }
    assert!(!ui.undo_table_edit().unwrap());
    assert_eq!(
        ui.table(0).unwrap().1.field(0, "pages"),
        Some(&Field::Number(2))
    );
    for _ in 0..32 {
        assert!(ui.redo_table_edit().unwrap());
    }
    assert!(!ui.redo_table_edit().unwrap());
    assert_eq!(
        ui.table(0).unwrap().1.field(0, "pages"),
        Some(&Field::Number(34))
    );
}
