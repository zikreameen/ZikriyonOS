//! Fixed-capacity dirty-region tracking for the no_std desktop compositor.
//!
//! The compositor owns invalidation geometry; applications submit logical damage
//! through shell services and never write to the framebuffer. Rectangles are expanded
//! by SHADOW_PAD before clipping so title-bar and window-shadow pixels are repainted.

pub const SHADOW_PAD: u32 = 8;
pub const MAX_DIRTY_RECTS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const EMPTY: Self = Self { x: 0, y: 0, width: 0, height: 0 };

    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Expand damage to cover soft shadows and anti-aliased window edges.
    pub fn with_shadow_pad(self, pad: u32) -> Self {
        let x = self.x.saturating_sub(pad);
        let y = self.y.saturating_sub(pad);
        let right = self.x.saturating_add(self.width).saturating_add(pad);
        let bottom = self.y.saturating_add(self.height).saturating_add(pad);
        Self::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }

    /// Clip a rectangle to the physical framebuffer dimensions.
    pub fn clipped(self, screen_width: u32, screen_height: u32) -> Self {
        let x = self.x.min(screen_width);
        let y = self.y.min(screen_height);
        let right = self.x.saturating_add(self.width).min(screen_width);
        let bottom = self.y.saturating_add(self.height).min(screen_height);
        Self::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }

    pub fn intersects_or_touches(self, other: Self) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.x <= other.x.saturating_add(other.width)
            && other.x <= self.x.saturating_add(self.width)
            && self.y <= other.y.saturating_add(other.height)
            && other.y <= self.y.saturating_add(self.height)
    }

    pub fn union(self, other: Self) -> Self {
        if self.is_empty() { return other; }
        if other.is_empty() { return self; }
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.x.saturating_add(self.width).max(other.x.saturating_add(other.width));
        let bottom = self.y.saturating_add(self.height).max(other.y.saturating_add(other.height));
        Self::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }
}

/// Bounded damage queue. If it fills, switch to a single full-screen redraw rather
/// than silently dropping invalidation and leaving stale pixels on screen.
pub struct DirtyRects {
    rects: [Rect; MAX_DIRTY_RECTS],
    len: usize,
    full_redraw: bool,
}

impl DirtyRects {
    pub const fn new() -> Self {
        Self { rects: [Rect::EMPTY; MAX_DIRTY_RECTS], len: 0, full_redraw: false }
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.full_redraw = false;
    }

    pub const fn needs_full_redraw(&self) -> bool { self.full_redraw }
    pub const fn len(&self) -> usize { self.len }
    pub const fn is_empty(&self) -> bool { self.len == 0 && !self.full_redraw }

    /// Add damage, including the Paper Glass shadow margin, then coalesce overlaps.
    pub fn add(&mut self, damage: Rect, screen_width: u32, screen_height: u32) {
        if self.full_redraw { return; }
        let clipped = damage.with_shadow_pad(SHADOW_PAD).clipped(screen_width, screen_height);
        if clipped.is_empty() { return; }

        let mut merged = clipped;
        let mut i = 0;
        while i < self.len {
            if merged.intersects_or_touches(self.rects[i]) {
                merged = merged.union(self.rects[i]);
                self.len -= 1;
                self.rects[i] = self.rects[self.len];
                i = 0;
            } else {
                i += 1;
            }
        }

        if self.len == MAX_DIRTY_RECTS {
            self.len = 0;
            self.full_redraw = true;
            return;
        }
        self.rects[self.len] = merged;
        self.len += 1;
    }

    pub fn get(&self, index: usize) -> Option<Rect> {
        if index < self.len { Some(self.rects[index]) } else { None }
    }

    pub fn full_screen(&mut self) {
        self.len = 0;
        self.full_redraw = true;
    }
}
