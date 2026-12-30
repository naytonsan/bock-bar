/// Pixel rectangle in client coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    /// Returns true if `(x, y)` lies within `[left, right)` and `[top, bottom)`.
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// Returns the horizontal center in pixels.
    pub fn center_x(self) -> i32 {
        (self.left + self.right) / 2
    }
}

/// Target identified under a pointer position in client coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarHitTarget {
    Shortcut(usize),
    EmptyArea,
}

/// Precomputed DPI-scaled rectangles for rendering and hit-testing the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarLayoutMetrics {
    pub bar_width: i32,
    pub bar_height: i32,
    pub icon_size: i32,
    pub slot_gap: i32,
    pub slot_rects: Vec<PixelRect>,
}

/// Scales a logical 96-DPI pixel value to the target monitor DPI.
pub fn scale_for_dpi(logical_px: i32, dpi: u32) -> i32 {
    let safe_dpi = dpi.max(96) as i64;
    ((logical_px as i64 * safe_dpi + 48) / 96) as i32
}

/// Computes centered slot rectangles for all pinned shortcuts.
pub fn compute_bar_layout(
    bar_width: i32,
    bar_height: i32,
    logical_icon_size: i32,
    shortcut_count: usize,
    dpi: u32,
) -> BarLayoutMetrics {
    let icon_size = scale_for_dpi(logical_icon_size, dpi);
    let slot_padding_x = scale_for_dpi(10, dpi);
    let slot_gap = scale_for_dpi(4, dpi);
    let slot_height = (bar_height - scale_for_dpi(6, dpi)).max(icon_size);
    let slot_width = (icon_size + slot_padding_x).max(slot_height);
    let top = (bar_height - slot_height) / 2;
    let bottom = top + slot_height;

    let total_width =
        shortcut_count as i32 * slot_width + (shortcut_count.saturating_sub(1)) as i32 * slot_gap;
    let mut current_x = ((bar_width - total_width) / 2).max(scale_for_dpi(8, dpi));

    let mut slot_rects = Vec::with_capacity(shortcut_count);
    for _ in 0..shortcut_count {
        slot_rects.push(PixelRect {
            left: current_x,
            top,
            right: current_x + slot_width,
            bottom,
        });
        current_x += slot_width + slot_gap;
    }

    BarLayoutMetrics {
        bar_width,
        bar_height,
        icon_size,
        slot_gap,
        slot_rects,
    }
}

/// Maps client coordinates `(x, y)` to a shortcut slot or empty area.
pub fn hit_test_bar(layout: &BarLayoutMetrics, x: i32, y: i32) -> BarHitTarget {
    if y < 0 || y >= layout.bar_height {
        return BarHitTarget::EmptyArea;
    }

    for (index, rect) in layout.slot_rects.iter().enumerate() {
        if rect.contains(x, y) {
            return BarHitTarget::Shortcut(index);
        }
    }

    BarHitTarget::EmptyArea
}

/// Computes the insertion slot index `[0..=slot_rects.len()]` for a drop at horizontal coordinate `x`.
pub fn compute_drop_slot_index(layout: &BarLayoutMetrics, x: i32) -> usize {
    for (index, rect) in layout.slot_rects.iter().enumerate() {
        if x < rect.center_x() {
            return index;
        }
    }
    layout.slot_rects.len()
}

/// Moves an item from `from_index` to insertion slot `to_index` (in the pre-removal index space).
pub fn reorder_shortcut_slice<T>(items: &mut [T], from_index: usize, to_index: usize) -> bool {
    if from_index >= items.len() {
        return false;
    }

    let clamped_target = to_index.min(items.len());
    let final_index = if clamped_target > from_index {
        clamped_target - 1
    } else {
        clamped_target
    };

    if from_index == final_index {
        return false;
    }

    if from_index < final_index {
        items[from_index..=final_index].rotate_left(1);
    } else {
        items[final_index..=from_index].rotate_right(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_for_dpi_handles_standard_windows_scales() {
        assert_eq!(scale_for_dpi(28, 96), 28);
        assert_eq!(scale_for_dpi(28, 120), 35);
        assert_eq!(scale_for_dpi(28, 144), 42);
        assert_eq!(scale_for_dpi(28, 192), 56);
    }

    #[test]
    fn layout_centers_slots_and_hit_tests_accurately() {
        let layout = compute_bar_layout(800, 44, 28, 3, 96);
        assert_eq!(layout.slot_rects.len(), 3);
        let first = layout.slot_rects[0];
        let last = layout.slot_rects[2];

        assert_eq!(
            hit_test_bar(&layout, first.center_x(), 22),
            BarHitTarget::Shortcut(0)
        );
        assert_eq!(
            hit_test_bar(&layout, last.center_x(), 22),
            BarHitTarget::Shortcut(2)
        );
        assert_eq!(hit_test_bar(&layout, 4, 22), BarHitTarget::EmptyArea);
        assert_eq!(hit_test_bar(&layout, last.right + 10, 22), BarHitTarget::EmptyArea);
        assert_eq!(hit_test_bar(&layout, first.center_x(), 50), BarHitTarget::EmptyArea);
    }

    #[test]
    fn drop_slot_index_follows_slot_centers() {
        let layout = compute_bar_layout(800, 44, 28, 2, 96);
        let s0 = layout.slot_rects[0];
        let s1 = layout.slot_rects[1];

        assert_eq!(compute_drop_slot_index(&layout, s0.left - 10), 0);
        assert_eq!(compute_drop_slot_index(&layout, s0.center_x() + 1), 1);
        assert_eq!(compute_drop_slot_index(&layout, s1.center_x() + 1), 2);
    }

    #[test]
    fn reorder_moves_left_and_right_correctly() {
        let mut items = vec!["a", "b", "c", "d"];
        assert!(reorder_shortcut_slice(&mut items, 0, 3));
        assert_eq!(items, vec!["b", "c", "a", "d"]);

        assert!(reorder_shortcut_slice(&mut items, 3, 1));
        assert_eq!(items, vec!["b", "d", "c", "a"]);

        assert!(!reorder_shortcut_slice(&mut items, 1, 1));
        assert!(!reorder_shortcut_slice(&mut items, 1, 2));
        assert!(!reorder_shortcut_slice(&mut items, 9, 0));
    }
}
