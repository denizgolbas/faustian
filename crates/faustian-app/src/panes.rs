//! Several chat panes in the window (9k7wqw; how many there may be is the limit `ui.maxPanes`,
//! `fa_islands::limits::MAX_PANES`): the layouts design/'s
//! Ajanlar offers (Izgara / Yığın / Odak, ⌥⌘1 / ⌥⌘2 / ⌥⌘3), and where each pane goes in the
//! island area when the shell page has not laid them out itself.
//!
//! The shown chat is the first pane: the grid's first cell (the tall one with three), the
//! stack's big one, the only one in focus.

/// The narrowest a pane is drawn (design/'s `.panes`: each pane ≥ 360 px).
pub const MIN_PANE: f64 = 360.0;

/// Between two panes: the shell page shows through.
pub const PANE_GAP: f64 = 8.0;

/// How the panes are laid out (design/'s templates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// Each pane in a cell of a grid.
    #[default]
    Grid,
    /// The shown one big; the others as strips beside it, their islands not drawn.
    Stack,
    /// The shown one alone.
    Focus,
}

impl Layout {
    /// The key table's name (`layout.set {mode}`).
    pub fn parse(mode: &str) -> Option<Layout> {
        match mode {
            "grid" => Some(Layout::Grid),
            "stack" => Some(Layout::Stack),
            "focus" => Some(Layout::Focus),
            _ => None,
        }
    }

    /// Its name, as [`Layout::parse`] reads it.
    pub fn as_str(self) -> &'static str {
        match self {
            Layout::Grid => "grid",
            Layout::Stack => "stack",
            Layout::Focus => "focus",
        }
    }
}

/// `n` lengths that fill `total` with `gap` between them; the last takes what rounding left.
fn cuts(total: f64, n: usize, gap: f64) -> Vec<(f64, f64)> {
    let each = ((total - gap * (n as f64 - 1.0)) / n as f64).floor();
    (0..n)
        .map(|i| {
            let at = i as f64 * (each + gap);
            let len = if i + 1 == n { total - at } else { each };
            (at, len)
        })
        .collect()
}

/// Where each of `n` panes goes in `area` (`[x, y, w, h]`, logical px) in [`Layout::Grid`]:
/// two side by side; three with the first as tall as the two others; four in two rows of two;
/// five or six in two rows of three; seven to nine in three columns, ten to twelve in four, more
/// in ⌈√n⌉ (the shell page's, `ui.maxPanes` raised). Fewer columns when they would be narrower
/// than [`MIN_PANE`]; none when not even two fit side by side.
pub fn grid(area: [f64; 4], n: usize) -> Option<Vec<[f64; 4]>> {
    let [x, y, w, h] = area;
    if n <= 1 {
        return Some(vec![area]);
    }
    let fits = |cols: usize| cols as f64 * MIN_PANE + (cols as f64 - 1.0) * PANE_GAP <= w;
    let mut cols = match n {
        0..=4 => 2,
        5..=9 => 3,
        10..=12 => 4,
        _ => (n as f64).sqrt().ceil() as usize,
    };
    while cols > 2 && !fits(cols) {
        cols -= 1;
    }
    if !fits(cols) {
        return None;
    }
    let xs = cuts(w, cols, PANE_GAP);
    let cell = |c: usize, (ry, rh): (f64, f64)| [x + xs[c].0, y + ry, xs[c].1, rh];
    if n == 3 && cols == 2 {
        let ys = cuts(h, 2, PANE_GAP);
        return Some(vec![[x, y, xs[0].1, h], cell(1, ys[0]), cell(1, ys[1])]);
    }
    let rows = n.div_ceil(cols);
    let ys = cuts(h, rows, PANE_GAP);
    Some((0..n).map(|i| cell(i % cols, ys[i / cols])).collect())
}

/// Where each of `n` panes goes in `area` in `layout`, the shown one first: in a grid as
/// [`grid`] says (none when they do not fit), else only the shown one, over the whole area, the
/// others not drawn (`None`).
pub fn places(layout: Layout, area: [f64; 4], n: usize) -> Option<Vec<Option<[f64; 4]>>> {
    match layout {
        Layout::Grid => grid(area, n).map(|g| g.into_iter().map(Some).collect()),
        Layout::Stack | Layout::Focus => Some((0..n).map(|i| (i == 0).then_some(area)).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: [f64; 4] = [281.0, 56.0, 1269.0, 693.0];

    /// Two panes side by side with a gap between them, as wide as each other within a pixel,
    /// filling the area; three with the first as tall as the others; four in two rows of two;
    /// six in two rows of three; each at least 360 px wide.
    #[test]
    fn the_grid_lays_out_up_to_six_panes() {
        let two = grid(AREA, 2).unwrap();
        assert_eq!(
            two,
            vec![[281.0, 56.0, 630.0, 693.0], [919.0, 56.0, 631.0, 693.0]]
        );
        let three = grid(AREA, 3).unwrap();
        assert_eq!(three[0], [281.0, 56.0, 630.0, 693.0]);
        assert_eq!(three[1], [919.0, 56.0, 631.0, 342.0]);
        assert_eq!(three[2], [919.0, 406.0, 631.0, 343.0]);
        let four = grid(AREA, 4).unwrap();
        assert_eq!((four[0][1], four[2][1]), (56.0, 406.0));
        assert_eq!((four[0][0], four[1][0], four[2][0]), (281.0, 919.0, 281.0));
        let six = grid([0.0, 0.0, 1200.0, 700.0], 6).unwrap();
        let xs: Vec<f64> = six.iter().map(|r| r[0]).collect();
        assert_eq!(xs, vec![0.0, 402.0, 804.0, 0.0, 402.0, 804.0]);
        assert!(six.iter().all(|r| r[2] >= MIN_PANE), "{six:?}");
        // Last cells reach the area's right and bottom edges.
        assert_eq!(six[5][0] + six[5][2], 1200.0);
        assert_eq!(six[5][1] + six[5][3], 700.0);
    }

    /// Seven to nine: three columns; ten to twelve: four; more: ⌈√n⌉, as many rows as it takes.
    #[test]
    fn the_grid_lays_out_more_than_six_panes() {
        let shape = |area: [f64; 4], n: usize| {
            let g = grid(area, n).unwrap();
            let mut xs: Vec<i64> = g.iter().map(|r| r[0] as i64).collect();
            let mut ys: Vec<i64> = g.iter().map(|r| r[1] as i64).collect();
            xs.sort();
            xs.dedup();
            ys.sort();
            ys.dedup();
            (g.len(), xs.len(), ys.len())
        };
        let wide = [0.0, 0.0, 3000.0, 1600.0];
        assert_eq!(shape(wide, 7), (7, 3, 3));
        assert_eq!(shape(wide, 9), (9, 3, 3));
        assert_eq!(shape(wide, 10), (10, 4, 3));
        assert_eq!(shape(wide, 12), (12, 4, 3));
        assert_eq!(shape(wide, 13), (13, 4, 4));
        assert_eq!(shape(wide, 17), (17, 5, 4));
        // No narrower than 360 px: three columns where four do not fit.
        assert_eq!(shape([0.0, 0.0, 1200.0, 900.0], 10), (10, 3, 4));
    }

    /// Too narrow for three columns of 360 px: two, in more rows; too narrow for two: none.
    #[test]
    fn the_grid_has_fewer_columns_where_they_do_not_fit() {
        let five = grid([0.0, 0.0, 1000.0, 900.0], 5).unwrap();
        let xs: Vec<f64> = five.iter().map(|r| r[0]).collect();
        assert_eq!(xs, vec![0.0, 504.0, 0.0, 504.0, 0.0]);
        assert_eq!(grid([0.0, 0.0, 727.0, 10.0], 2), None);
        assert!(grid([0.0, 0.0, 728.0, 10.0], 2).is_some());
        assert_eq!(grid(AREA, 1), Some(vec![AREA]));
    }

    /// Stack and focus draw only the shown one, over the whole area.
    #[test]
    fn stack_and_focus_draw_the_shown_one_alone() {
        for layout in [Layout::Stack, Layout::Focus] {
            assert_eq!(places(layout, AREA, 3), Some(vec![Some(AREA), None, None]));
        }
        assert_eq!(Layout::parse("stack"), Some(Layout::Stack));
        assert_eq!(Layout::parse(Layout::Focus.as_str()), Some(Layout::Focus));
        assert_eq!(Layout::parse("tabs"), None);
    }
}
