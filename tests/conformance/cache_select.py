"""Choose the first short scan using three indexed ranges in a staged reader."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_worker import replace_once


PREDICTION = """            let predicted = if matches!(self.next_cache, CacheHint::Measure) { None }
                            else { self.predict_fit()? };"""
SELECT = """            let (predicted, use_bitmap) = if matches!(self.next_cache, CacheHint::Measure) {
                (None, false)
            } else { self.select_scan(|| cancelled())? };
            if use_bitmap {
                if let Some((result, rows, bytes)) = self.scan_hits(query, capacity, predicted, || cancelled())? {
                    if predicted.is_some() {
                        eprintln!("text cache limit {}", LIMIT);
                        self.next_cache = CacheHint::Rejected;
                    } else {
                        eprintln!("text auto budget {} {}", rows, bytes);
                        self.next_cache = CacheHint::Measure;
                    }
                    self.text_cache = TextCache::Off;
                    return Ok(result);
                }
            }"""


def select_scan(text):
    # A prefix that cannot fit would only measure the snapshot. Do not
    # allocate a speculative text cache in this case. Return the exact size
    # to the same budget diagnostic used by the ordered reader.
    scan = Path(__file__).with_name("cache_bitmap.rt").read_text()
    scan = replace_once(scan, "capacity: usize, layout: Layout,", "capacity: usize, plan: Option<Layout>,")
    scan = replace_once(scan, "Checked<Option<Scan>> {", """Checked<Option<(Scan, usize, usize)>> {
        let layout = plan.unwrap_or(Layout::Flat);""")
    scan = replace_once(scan, "Some(Storage::new(layout))", "plan.map(Storage::new)")
    scan = replace_once(scan, "Ok(Some(result))", "Ok(Some((result, rows, bytes)))")
    return replace_once(text, PREDICTION, SELECT) + Path(__file__).with_suffix(".rt").read_text() + scan


def instrument_select(text):
    text = 'unsafe extern "C" { fn select_checkpoint(); }\n' + select_scan(text)
    marker = "            bytes += self.sample_range(start)?;"
    text = replace_once(text, marker, marker + '''
            eprintln!("sample {} {}", start, bytes);
            if start != 0 { unsafe { select_checkpoint(); } }''')
    marker = "        Ok((prefix, self.cache_policy.layout(rows, estimate).is_none()))"
    return replace_once(text, marker, '''        eprintln!("estimate {} {}", rows, estimate);
''' + marker)
