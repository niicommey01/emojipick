use crate::data;
use crate::history::History;
use crate::search;
use std::time::SystemTime;

pub fn search_lines(query: &str, limit: usize) -> Vec<String> {
    let ds = data::load();
    let history = History::new(0);
    search::rank(&ds, query, &history, SystemTime::now(), limit)
        .into_iter()
        .map(|e| format!("{}\t{}\t{}", e.char, e.name, e.shortcodes.join(",")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_lines_are_tab_separated() {
        let lines = search_lines("joy", 1);
        assert!(lines[0].starts_with("😂\tface with tears of joy\t"));
    }
}
