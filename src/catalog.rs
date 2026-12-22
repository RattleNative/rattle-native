use rattle_native::RowChange;

rattle_native::bridge_record! {
    struct SearchInput { query: String, limit: i64 }
}

rattle_native::bridge_record! {
    struct SearchResult { matches: i64, summary: String, titles: Vec<String> }
}

rattle_native::bridge_record! {
    struct Book { id: i64, title: String, author: String, pages: i64 }
}

rattle_native::bridge_record! {
    struct BrowseInput { order: i64 }
}

rattle_native::bridge_record! {
    struct Shelf { books: Vec<Book>, summary: String }
}

// Fictional titles and stable source IDs shared by both examples.
const CATALOG: [(i64, &str, &str, i64); 8] = [
    (101, "Rust for desktop apps", "Nora Lin", 248),
    (102, "Rust and TypeScript", "Evan Hill", 176),
    (103, "Testing Rust libraries", "Ari Chan", 120),
    (104, "Async Rust in practice", "Lena Reed", 312),
    (105, "Building a Rust CLI", "Ivy Park", 144),
    (106, "Layout with Taffy", "Ari Chan", 208),
    (107, "Native text input", "Nora Lin", 96),
    (108, "Designing keyboard shortcuts", "Ivy Park", 112),
];

fn browse(input: BrowseInput) -> Result<Shelf, String> {
    let mut books: Vec<_> = CATALOG
        .iter()
        .map(|&(id, title, author, pages)| Book {
            id,
            title: title.into(),
            author: author.into(),
            pages,
        })
        .collect();
    let order = match input.order {
        1 => {
            books.sort_by(|a, b| a.title.cmp(&b.title));
            "title"
        }
        2 => {
            books.sort_by_key(|b| b.pages);
            "page count"
        }
        _ => return Err("Unknown sort order".into()),
    };
    Ok(Shelf {
        summary: format!("{} books sorted by {order}", books.len()),
        books,
    })
}

fn search(input: SearchInput) -> Result<SearchResult, String> {
    if !(1..=8).contains(&input.limit) {
        return Err("Choose a limit from 1 to 8".into());
    }
    let query = input.query.trim().to_lowercase();
    let mut titles: Vec<_> = CATALOG
        .iter()
        .map(|&(_, title, _, _)| title)
        .filter(|title| title.to_lowercase().contains(&query))
        .map(|title| title.to_string())
        .collect();
    let matches = titles.len() as i64;
    titles.truncate(input.limit as usize);
    let summary = format!("Showing {} of {matches} results", titles.len());
    Ok(SearchResult {
        matches,
        summary,
        titles,
    })
}

rattle_native::bridge_record! {
    struct Reading { id: i64, title: String, author: String, star: String }
}

rattle_native::bridge_record! {
    struct Sample { limit: i64 }
}

rattle_native::bridge_record! {
    struct ReadingList { entries: Vec<Reading> }
}

rattle_native::bridge_record! {
    struct Rename { title: String }
}

rattle_native::bridge_record! {
    struct BookForm { title: String, author: String }
}

fn add_book(id: i64, input: BookForm) -> Result<Reading, String> {
    let title = input.title.trim();
    let author = input.author.trim();
    if title.is_empty() || author.is_empty() {
        return Err("Enter a title and author".into());
    }
    Ok(Reading {
        id,
        title: title.into(),
        author: author.into(),
        star: "☆".into(),
    })
}

fn edit_book(mut book: Reading, input: BookForm) -> Result<RowChange<Reading>, String> {
    let title = input.title.trim();
    let author = input.author.trim();
    if title.is_empty() && author.is_empty() {
        return Err("Enter a new title or author".into());
    }
    if !title.is_empty() {
        book.title = title.into();
    }
    if !author.is_empty() {
        book.author = author.into();
    }
    Ok(RowChange::Update(book))
}

fn load_reading(input: Sample) -> Result<ReadingList, String> {
    if !(1..=8).contains(&input.limit) {
        return Err("Choose a limit from 1 to 8".into());
    }
    let entries = CATALOG
        .iter()
        .take(input.limit as usize)
        .map(|&(id, title, author, _)| Reading {
            id,
            title: title.into(),
            author: author.into(),
            star: "☆".into(),
        })
        .collect();
    Ok(ReadingList { entries })
}

pub fn bridge() -> Result<rattle_native::Bridge, &'static str> {
    let mut bridge = rattle_native::Bridge::default();
    crate::planner::register(&mut bridge)?;
    crate::study::register(&mut bridge)?;
    bridge.register("search", search)?;
    bridge.register("browse", browse)?;
    bridge.register("loadReading", load_reading)?;
    bridge.register_insert("addBook", add_book)?;
    bridge.register_row_with("editBook", edit_book)?;
    bridge.register_row("favorite", |mut book: Reading| {
        book.star = if book.star == "★" { "☆" } else { "★" }.into();
        Ok(RowChange::Update(book))
    })?;
    bridge.register_row_with("rename", |mut book: Reading, input: Rename| {
        let title = input.title.trim();
        if title.is_empty() {
            return Err("Enter a new title first".into());
        }
        book.title = title.into();
        Ok(RowChange::Update(book))
    })?;
    bridge.register_row("deleteBook", |_: Reading| Ok(RowChange::Remove))?;
    Ok(bridge)
}
