use std::ops::Range;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, IntoElement, Pixels, Rems, Window, canvas, div,
    point, prelude::*, size,
};

/// Drawn above and below the view, for Tab.
const BEYOND: usize = 4;

/// Rows of one height in a column that scrolls together with other things. They
/// have the room of all, and only those in sight are built. A list of its own
/// would also scroll by itself.
pub fn rows_in_sight<V: 'static>(
    view: Entity<V>,
    count: usize,
    height: Rems,
    draw: impl FnOnce(&mut V, Range<usize>, &mut Context<V>) -> Vec<AnyElement> + 'static,
) -> impl IntoElement {
    let prepare = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        let row = height.to_pixels(window.rem_size());
        let sight = window.content_mask().bounds;
        let rows_to = |y: Pixels| ((y - bounds.top()) / row).max(0.);
        let first = (rows_to(sight.top()).floor() as usize).saturating_sub(BEYOND);
        let end = (rows_to(sight.bottom()).ceil() as usize + BEYOND).min(count);
        if first >= end {
            return Vec::new();
        }
        let rows = view.update(cx, |view, cx| draw(view, first..end, cx));
        // As wide as the column, which no row knows by itself.
        let whole = |row| div().size_full().flex().flex_col().child(row);
        let rows = rows.into_iter().map(|row| whole(row).into_any_element());
        let mut rows: Vec<_> = rows.collect();
        for (element, index) in rows.iter_mut().zip(first..) {
            let origin = bounds.origin + point(Pixels::ZERO, row * index as f32);
            element.prepaint_as_root(origin, size(bounds.size.width, row).into(), window, cx);
        }
        rows
    };
    canvas(prepare, |_, rows: Vec<AnyElement>, window, cx| {
        for mut row in rows {
            row.paint(window, cx);
        }
    })
    .w_full()
    .flex_none()
    .h(height * count as f32)
}

#[cfg(test)]
mod tests {
    use gpui::{Render, TestAppContext, px};

    use super::{super::measure::dp, *};

    struct Column {
        above: f32,
        built: Range<usize>,
    }

    impl Render for Column {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let rows = rows_in_sight(cx.entity(), 300, dp(44.), |this, shown, _| {
                this.built = shown.clone();
                let row = |index| div().debug_selector(move || format!("row {index}"));
                shown
                    .map(|index| row(index).h(dp(44.)).into_any_element())
                    .collect()
            });
            let moved = div().absolute().w_full().top(px(-self.above));
            div().size_full().overflow_hidden().child(moved.child(rows))
        }
    }

    #[gpui::test]
    fn only_rows_in_sight_are_built_and_each_stands_at_its_place(cx: &mut TestAppContext) {
        let (column, cx) = cx.add_window_view(|_, _| Column {
            above: 0.,
            built: 0..0,
        });
        cx.simulate_resize(gpui::size(px(600.), px(440.)));
        for (above, built) in [(0., 0..14), (4400., 96..114), (12_980., 291..300)] {
            column.update(cx, |column, cx| {
                column.above = above;
                cx.notify();
            });
            cx.run_until_parked();
            assert_eq!(column.read_with(cx, |it, _| it.built.clone()), built);
        }
        let last = cx.debug_bounds("row 299").expect("the last row");
        assert_eq!(last.top(), px(299. * 44. - 12_980.));
        assert_eq!(last.size, gpui::size(px(600.), px(44.)));
    }
}
