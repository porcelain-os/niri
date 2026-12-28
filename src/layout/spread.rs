//! Porcelain: the overview shows every window of a desktop at once, side by side, as on a Mac. The
//! desktop itself stays as it is; the windows on it become smaller and glide apart, so that none
//! covers another.

use std::cmp::Ordering;

use niri_config::porcelain::theme::{space, spread as design};
use smithay::utils::{Logical, Point, Rectangle, Size};

/// Space between the windows, and around them.
const GAP: f64 = space::HUGE;

/// Even one small window becomes a little smaller, to show that this isn't the usual desktop.
const LARGEST: f64 = design::LARGEST;

/// Where a window goes: it is scaled around the corner of the desktop, and then moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub scale: f64,
    pub offset: Point<f64, Logical>,
}

impl Place {
    /// The window's rectangle, once it is there.
    pub fn apply(&self, window: Rectangle<f64, Logical>) -> Rectangle<f64, Logical> {
        Rectangle::new(
            window.loc.upscale(self.scale) + self.offset,
            window.size.upscale(self.scale),
        )
    }

    /// The point on the window's desktop that a point on the screen shows.
    pub fn undo(&self, point: Point<f64, Logical>) -> Point<f64, Logical> {
        (point - self.offset).downscale(self.scale)
    }
}

fn center(window: &Rectangle<f64, Logical>) -> Point<f64, Logical> {
    window.loc + window.size.downscale(2.).to_point()
}

fn by(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

/// The windows in rows, from top to bottom and left to right, close to where they were.
fn rows(windows: &[Rectangle<f64, Logical>], count: usize) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..windows.len()).collect();
    order.sort_by(|&a, &b| by(center(&windows[a]).y, center(&windows[b]).y));
    let mut rows = Vec::with_capacity(count);
    let mut rest = &order[..];
    for left in (1..=count).rev() {
        let (row, after) = rest.split_at(rest.len().div_ceil(left));
        let mut row = row.to_vec();
        row.sort_by(|&a, &b| by(center(&windows[a]).x, center(&windows[b]).x));
        rows.push(row);
        rest = after;
    }
    rows
}

fn row_size(windows: &[Rectangle<f64, Logical>], row: &[usize]) -> Size<f64, Logical> {
    row.iter().fold(Size::default(), |size, &i| {
        let window = windows[i].size;
        Size::from((size.w + window.w, f64::max(size.h, window.h)))
    })
}

/// Finds a place in `area` for each window. `progress` goes from 0, where they are, to 1.
pub fn spread(
    windows: &[Rectangle<f64, Logical>],
    area: Rectangle<f64, Logical>,
    progress: f64,
) -> Vec<Place> {
    let inside = Size::<f64, Logical>::from((
        f64::max(1., area.size.w - 2. * GAP),
        f64::max(1., area.size.h - 2. * GAP),
    ));

    // As many rows as leave the windows the largest. All become smaller alike, so a small window
    // still looks small.
    let mut best: Option<(f64, Vec<Vec<usize>>)> = None;
    for count in 1..=windows.len() {
        let rows = rows(windows, count);
        let sizes = rows.iter().map(|row| (row.len(), row_size(windows, row)));
        let widest = sizes.clone().map(|(len, size)| {
            let gaps = GAP * (len - 1) as f64;
            f64::max(1., inside.w - gaps) / f64::max(1., size.w)
        });
        let height: f64 = sizes.map(|(_, size)| size.h).sum();
        let gaps = GAP * (count - 1) as f64;
        let highest = f64::max(1., inside.h - gaps) / f64::max(1., height);
        let scale = widest.fold(f64::min(highest, LARGEST), f64::min);
        if best.as_ref().is_none_or(|(most, _)| scale > *most) {
            best = Some((scale, rows));
        }
    }
    let Some((scale, rows)) = best else {
        return Vec::new();
    };

    let mut places = vec![
        Place {
            scale: 1.,
            offset: Point::default(),
        };
        windows.len()
    ];
    let heights = rows.iter().map(|row| row_size(windows, row).h * scale);
    let all = heights.sum::<f64>() + GAP * (rows.len() - 1) as f64;
    let mut y = area.loc.y + (area.size.h - all) / 2.;
    for row in rows {
        let size = row_size(windows, &row).upscale(scale);
        let mut x = area.loc.x + (area.size.w - size.w - GAP * (row.len() - 1) as f64) / 2.;
        for i in row {
            let window = windows[i];
            let end = Point::from((x, y + (size.h - window.size.h * scale) / 2.));
            // The corner glides in a straight line.
            let now = 1. + (scale - 1.) * progress;
            let corner = window.loc + (end - window.loc).upscale(progress);
            places[i] = Place {
                scale: now,
                offset: corner - window.loc.upscale(now),
            };
            x += window.size.w * scale + GAP;
        }
        y += size.h + GAP;
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rectangle<f64, Logical> {
        window(0., 30., 1536., 762.)
    }

    fn window(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, Logical> {
        Rectangle::new(Point::from((x, y)), Size::from((w, h)))
    }

    fn check(windows: &[Rectangle<f64, Logical>]) -> Vec<Rectangle<f64, Logical>> {
        let places = spread(windows, area(), 1.);
        let there: Vec<_> = places
            .iter()
            .zip(windows)
            .map(|(p, w)| p.apply(*w))
            .collect();
        for (i, one) in there.iter().enumerate() {
            assert!(area().contains_rect(*one), "{one:?}");
            for other in &there[..i] {
                let both = one.intersection(*other);
                assert!(
                    both.is_none_or(|both| both.size.w < 0.01 || both.size.h < 0.01),
                    "{one:?} {other:?}"
                );
            }
        }
        there
    }

    #[test]
    fn no_window_covers_another() {
        check(&[]);
        check(&[window(100., 100., 660., 440.)]);
        check(&[window(0., 0., 1536., 864.); 4]);
        let many: Vec<_> = (0..23)
            .map(|i| {
                let i = f64::from(i);
                window(i * 17., i * 11., 300. + i * 40., 900. - i * 30.)
            })
            .collect();
        check(&many);
    }

    #[test]
    fn they_stay_on_their_side() {
        let there = check(&[
            window(700., 100., 600., 500.),
            window(100., 120., 600., 500.),
        ]);
        assert!(there[1].loc.x < there[0].loc.x);
        let there = check(&[
            window(10., 500., 1500., 290.),
            window(10., 100., 1500., 290.),
        ]);
        assert!(there[1].loc.y < there[0].loc.y);
    }

    #[test]
    fn they_start_where_they_are() {
        let windows = [window(50., 60., 700., 500.), window(300., 90., 900., 600.)];
        for (place, window) in spread(&windows, area(), 0.).iter().zip(windows) {
            assert_eq!(place.apply(window), window);
            let half = spread(&windows, area(), 0.5)[0];
            let point = Point::from((333., 222.));
            let back = half.undo(point).upscale(half.scale) + half.offset;
            assert!((back.x - point.x).abs() < 1e-9 && (back.y - point.y).abs() < 1e-9);
        }
    }
}
