use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::model::{FolderIndex, MAX_INDEX_PATHS};

impl FolderIndex {
    /// CPU-only part of the search: parallel fuzzy scoring, sorted by score
    /// descending, truncated to `n`. No filesystem access - safe to run on
    /// the UI thread even with a cold disk.
    pub fn search_scored(&self, query: &str, n: usize) -> Vec<(String, i32)> {
        let n = n.min(MAX_INDEX_PATHS);
        if query.is_empty() || self.paths.is_empty() || n == 0 {
            return Vec::new();
        }
        let q_lower: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();

        let top = self
            .paths
            .par_iter()
            .filter_map(|path| {
                let path: &str = path.as_ref();
                fuzzy_score_chars(&q_lower, path).map(|score| (score, path))
            })
            .fold(BinaryHeap::new, |mut heap, candidate| {
                retain_best(&mut heap, candidate, n);
                heap
            })
            .reduce(BinaryHeap::new, |mut left, right| {
                for Reverse(candidate) in right {
                    retain_best(&mut left, candidate, n);
                }
                left
            });
        let mut scored: Vec<(String, i32)> = top
            .into_iter()
            .map(|Reverse((score, path))| (path.to_owned(), score))
            .collect();
        scored.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.1));
        scored
    }
}

fn retain_best<'a>(heap: &mut BinaryHeap<Reverse<(i32, &'a str)>>, item: (i32, &'a str), n: usize) {
    heap.push(Reverse(item));
    if heap.len() > n {
        heap.pop();
    }
}

/// Subsequence Unicode character fuzzy scoring (`R2-2-009`). Returns
/// `Some(score)` if all query characters appear in `target` in order
/// (Unicode case-insensitive), or `None` otherwise.
#[cfg(test)]
pub(super) fn fuzzy_score(query: &str, target: &str) -> Option<i32> {
    let q_lower: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    fuzzy_score_chars(&q_lower, target)
}

/// Allocation-free Unicode character subsequence scorer against a pre-lowercased
/// query slice (`query_lower`).
pub(super) fn fuzzy_score_chars(query_lower: &[char], target: &str) -> Option<i32> {
    if query_lower.is_empty() {
        return Some(0);
    }
    if target.is_empty() {
        return None;
    }

    let basename_byte_start = target.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0);

    let mut score: i32 = 0;
    let mut consecutive: i32 = 0;
    let mut qi = 0;
    let mut last_match_idx: Option<usize> = None;
    let mut matched_in_basename = false;
    let mut prev_char: Option<char> = None;
    let mut char_len: usize = 0;

    let mut record_match = |ti: usize, byte_idx: usize, prev: Option<char>| {
        score += 4;
        if let Some(last) = last_match_idx {
            if last + 1 == ti {
                consecutive += 1;
                score += 3 * consecutive;
            } else {
                consecutive = 0;
                let gap = (ti - last - 1).min(20) as i32;
                score -= gap;
            }
        } else if ti == 0 {
            score += 12;
        }
        if prev.is_some_and(|c| matches!(c, '/' | '\\' | '_' | '-' | '.' | ' ')) {
            score += 8;
        }
        if byte_idx >= basename_byte_start && !matched_in_basename {
            matched_in_basename = true;
            score += 30;
        }
        last_match_idx = Some(ti);
    };

    for (ti, (byte_idx, tc)) in target.char_indices().enumerate() {
        char_len = ti + 1;
        if qi < query_lower.len() {
            if tc.is_ascii() {
                if tc.to_ascii_lowercase() == query_lower[qi] {
                    record_match(ti, byte_idx, prev_char);
                    qi += 1;
                }
            } else {
                let mut matched_here = false;
                for lc in tc.to_lowercase() {
                    if qi < query_lower.len() && lc == query_lower[qi] {
                        if !matched_here {
                            record_match(ti, byte_idx, prev_char);
                            matched_here = true;
                        }
                        qi += 1;
                    }
                }
            }
        }
        prev_char = Some(tc);
    }

    if qi == query_lower.len() {
        let len_penalty = (char_len as i32 / 8).min(20);
        Some(score - len_penalty)
    } else {
        None
    }
}
