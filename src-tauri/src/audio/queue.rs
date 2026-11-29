use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub track_id: Option<i64>,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub cover: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

/// Play order over `items`. `order[pos]` is the index of the item playing now.
#[derive(Default)]
pub struct Queue {
    pub items: Vec<QueueItem>,
    order: Vec<usize>,
    pos: usize,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Queue {
    pub fn set(&mut self, items: Vec<QueueItem>, start: usize) {
        self.items = items;
        self.rebuild_order(start.min(self.items.len().saturating_sub(1)));
    }

    pub fn current_index(&self) -> Option<usize> {
        self.order.get(self.pos).copied()
    }

    pub fn current(&self) -> Option<&QueueItem> {
        self.current_index().and_then(|i| self.items.get(i))
    }

    /// Jump to an item by its index in `items`.
    pub fn jump(&mut self, index: usize) -> bool {
        match self.order.iter().position(|&i| i == index) {
            Some(p) => {
                self.pos = p;
                true
            }
            None => false,
        }
    }

    /// Move to the next item. `auto` = the track ended by itself (repeat-one applies only then).
    pub fn advance(&mut self, auto: bool) -> bool {
        if self.order.is_empty() {
            return false;
        }
        if auto && self.repeat == Repeat::One {
            return true;
        }
        if self.pos + 1 < self.order.len() {
            self.pos += 1;
            true
        } else if self.repeat != Repeat::Off {
            self.pos = 0;
            true
        } else {
            false
        }
    }

    pub fn has_next(&self) -> bool {
        !self.order.is_empty() && (self.pos + 1 < self.order.len() || self.repeat != Repeat::Off)
    }

    pub fn has_prev(&self) -> bool {
        self.pos > 0 || (self.repeat == Repeat::All && !self.order.is_empty())
    }

    pub fn back(&mut self) -> bool {
        if self.pos > 0 {
            self.pos -= 1;
            true
        } else if self.repeat == Repeat::All && !self.order.is_empty() {
            self.pos = self.order.len() - 1;
            true
        } else {
            false
        }
    }

    pub fn append(&mut self, items: Vec<QueueItem>) {
        let start = self.items.len();
        self.items.extend(items);
        self.order.extend(start..self.items.len());
    }

    /// Insert right after the current item ("play next").
    pub fn insert_next(&mut self, items: Vec<QueueItem>) {
        // In order: inserted in the visible list too, so the queue panel shows them next.
        if !self.shuffle && !self.order.is_empty() {
            let at = self.current_index().map_or(0, |c| c + 1);
            self.items.splice(at..at, items);
            self.order = (0..self.items.len()).collect();
            return;
        }
        let start = self.items.len();
        let n = items.len();
        self.items.extend(items);
        let at = if self.order.is_empty() { 0 } else { self.pos + 1 };
        self.order.splice(at..at, start..start + n);
    }

    /// Remove an item by its index in `items`. Returns true if it was the current one.
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        let was_current = self.current_index() == Some(index);
        self.items.remove(index);
        if let Some(p) = self.order.iter().position(|&i| i == index) {
            self.order.remove(p);
            if p < self.pos || (self.pos >= self.order.len() && self.pos > 0) {
                self.pos -= 1;
            }
        }
        for i in self.order.iter_mut() {
            if *i > index {
                *i -= 1;
            }
        }
        was_current
    }

    /// Move an item in `items` (display order) from one index to another.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        let remap = |i: usize| -> usize {
            if i == from {
                to
            } else if from < to && i > from && i <= to {
                i - 1
            } else if from > to && i >= to && i < from {
                i + 1
            } else {
                i
            }
        };
        if self.shuffle {
            for i in self.order.iter_mut() {
                *i = remap(*i);
            }
        } else {
            let cur = self.current_index().map(remap);
            self.order = (0..self.items.len()).collect();
            if let Some(c) = cur {
                self.pos = c;
            }
        }
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        let cur = self.current_index().unwrap_or(0);
        self.rebuild_order(cur);
    }

    fn rebuild_order(&mut self, current: usize) {
        let n = self.items.len();
        if n == 0 {
            self.order.clear();
            self.pos = 0;
            return;
        }
        if self.shuffle {
            let mut rest: Vec<usize> = (0..n).filter(|&i| i != current).collect();
            shuffle(&mut rest);
            self.order = std::iter::once(current).chain(rest).collect();
            self.pos = 0;
        } else {
            self.order = (0..n).collect();
            self.pos = current;
        }
    }
}

// shortcut: xorshift seeded by the clock; fine for a play order, never for anything security related.
fn shuffle(v: &mut [usize]) {
    let mut x = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(n: usize) -> Vec<QueueItem> {
        (0..n)
            .map(|i| QueueItem {
                track_id: Some(i as i64),
                path: format!("{i}.mp3"),
                title: format!("t{i}"),
                artist: String::new(),
                album: String::new(),
                duration: 0.0,
                cover: None,
            })
            .collect()
    }

    #[test]
    fn linear_advance_and_repeat() {
        let mut q = Queue::default();
        q.set(items(3), 1);
        assert_eq!(q.current_index(), Some(1));
        assert!(q.advance(true));
        assert_eq!(q.current_index(), Some(2));
        assert!(!q.advance(true));
        q.repeat = Repeat::All;
        assert!(q.advance(true));
        assert_eq!(q.current_index(), Some(0));
        q.repeat = Repeat::One;
        assert!(q.advance(true));
        assert_eq!(q.current_index(), Some(0));
        assert!(q.advance(false)); // manual "next" ignores repeat-one
        assert_eq!(q.current_index(), Some(1));
        assert!(q.back());
        assert_eq!(q.current_index(), Some(0));
    }

    #[test]
    fn shuffle_keeps_current_first_and_covers_all() {
        let mut q = Queue::default();
        q.set(items(50), 7);
        q.set_shuffle(true);
        assert_eq!(q.current_index(), Some(7));
        let mut seen = vec![q.current_index().unwrap()];
        while q.advance(false) {
            seen.push(q.current_index().unwrap());
        }
        seen.sort();
        assert_eq!(seen, (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn remove_and_move_keep_current() {
        let mut q = Queue::default();
        q.set(items(5), 2);
        assert!(!q.remove(0));
        assert_eq!(q.current().unwrap().title, "t2");
        q.move_item(1, 3); // move the current item
        assert_eq!(q.current().unwrap().title, "t2");
        assert_eq!(q.items[3].title, "t2");
        q.insert_next(items(1));
        let cur = q.current_index().unwrap();
        assert_eq!(q.items[cur + 1].title, "t0", "shown right after the current item");
        assert!(q.advance(false));
        assert_eq!(q.current().unwrap().title, "t0");
        // removing the last item while it plays keeps a valid position
        let mut q = Queue::default();
        q.set(items(2), 1);
        assert!(q.remove(1));
        assert_eq!(q.current().unwrap().title, "t0");
    }
}
