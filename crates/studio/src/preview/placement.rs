use tiny_throttle::world::editor::{self, Object};

const CAPACITY: usize = 32;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Placement {
    solids: [Object; CAPACITY],
    count: usize,
    pub selected: usize,
    pub palette: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Change {
    Added(usize),
    Edited(usize, Object),
    Removed(usize, Object),
}

/// A drag records a single previous transform. History stays local to the
/// current A/B look and is intentionally absent from exported scenes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct History([Option<Change>; CAPACITY]);

impl History {
    pub(crate) fn available(&self) -> bool {
        self.0.first().is_some_and(Option::is_some)
    }

    fn push(&mut self, change: Change) {
        self.0.rotate_right(1);
        if let Some(first) = self.0.first_mut() {
            *first = Some(change);
        }
    }

    pub(crate) fn remember(&mut self, p: &Placement) {
        if let Some(&obj) = p.objects().get(p.selected) {
            self.push(Change::Edited(p.selected, obj));
        }
    }

    pub(crate) fn undo(&mut self, p: &mut Placement) {
        let Some(change) = self.0.first_mut().and_then(Option::take) else {
            return;
        };
        self.0.rotate_left(1);
        match change {
            Change::Added(previous) => {
                p.count = p.count.saturating_sub(1);
                if let Some(item) = p.solids.get_mut(p.count) {
                    *item = Object::default();
                }
                p.selected = previous;
            }
            Change::Edited(index, obj) | Change::Removed(index, obj) => {
                if matches!(change, Change::Removed(..)) {
                    p.count += 1;
                    p.solids
                        .split_at_mut(p.count)
                        .0
                        .split_at_mut(index)
                        .1
                        .rotate_right(1);
                }
                if let Some(item) = p.solids.get_mut(index) {
                    *item = obj;
                }
                p.selected = index;
            }
        }
    }
}

impl Placement {
    pub(crate) fn full(&self) -> bool {
        self.count == CAPACITY
    }

    pub(crate) fn objects(&self) -> &[Object] {
        self.solids.split_at(self.count).0
    }

    pub(crate) fn add(&mut self, history: &mut History, x: f32, y: f32) -> Result<(), String> {
        let [w, d, h] = editor::preset(self.palette).1;
        *self
            .solids
            .get_mut(self.count)
            .ok_or_else(|| format!("Placement limit reached ({CAPACITY})"))? = Object {
            kind: self.palette,
            bounds: [x, y, h * 0.5, w, d, h],
            yaw: 0.,
        };
        history.push(Change::Added(self.selected));
        self.selected = self.count;
        self.count += 1;
        Ok(())
    }

    pub(crate) fn remove(&mut self, history: &mut History) {
        if let Some(&obj) = self.objects().get(self.selected) {
            history.push(Change::Removed(self.selected, obj));
            self.solids.split_at_mut(self.selected).1.rotate_left(1);
            if let Some(last) = self.solids.last_mut() {
                *last = Object::default();
            }
            self.count -= 1;
            self.selected = self.selected.min(self.count.saturating_sub(1));
        }
    }

    pub(crate) fn selected_mut(&mut self) -> Option<&mut Object> {
        self.solids
            .split_at_mut(self.count)
            .0
            .get_mut(self.selected)
    }

    pub(crate) fn select(&mut self, index: usize) -> Result<(), String> {
        if index >= self.count {
            return Err("No such object".into());
        }
        self.selected = index;
        Ok(())
    }

    pub(crate) fn cycle(&mut self, next: bool) {
        if self.count != 0 {
            self.selected = (self.selected + if next { 1 } else { self.count - 1 }) % self.count;
        }
    }
}
