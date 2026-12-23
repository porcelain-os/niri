use std::cmp::{max, min};
use std::collections::BTreeSet;
use std::sync::Arc;

use smithay::utils::{Logical, Physical, Point, Rectangle, Scale};
use smithay::wayland::compositor::{RectangleKind, RegionAttributes};

/// Helper for fractionally transforming an i32 region while preserving adjacent rects.
///
/// Naively applying floating point transforms may cause adjacent rects to go misaligned due to
/// rounding differences. This struct helps apply the transforms in such a way as to preserve
/// alignment.
#[derive(Debug, Clone)]
pub struct TransformedRegion {
    /// Non-overlapping rects (usually in surface-local coordinates).
    pub rects: Arc<Vec<Rectangle<i32, Logical>>>,
    /// Scale to apply to each rect.
    pub scale: Scale<f64>,
    /// Translation to apply to each rect after scaling.
    pub offset: Point<f64, Logical>,
    /// Porcelain: the rounded rects that the rects make up, if they do.
    pub shapes: Option<Arc<Vec<RoundedRect>>>,
}

/// Porcelain: a rounded rect, described by a region with whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundedRect {
    pub rect: Rectangle<i32, Logical>,
    pub radius: i32,
}

impl RoundedRect {
    /// How far in from the sides the region's row `row` starts: the pixels that are all inside.
    fn inset(&self, row: i32) -> i32 {
        let row = min(row, self.rect.size.h - 1 - row);
        if row >= self.radius {
            return 0;
        }
        let (r, up) = (f64::from(self.radius), f64::from(self.radius - row));
        (r - f64::max(0., r * r - up * up).sqrt()).ceil() as i32
    }

    /// Finds the shape that `rows` (from top to bottom, each below the last) were made from.
    fn from_rows(rows: &[Rectangle<i32, Logical>]) -> Option<Self> {
        let first = rows.first()?;
        let last = rows.last()?;
        let widest = rows.iter().max_by_key(|row| row.size.w)?;
        // A pill has no row of its full width.
        [0, 1].into_iter().find_map(|more| {
            let w = widest.size.w + more * 2;
            let shape = Self {
                rect: Rectangle::from_extremities(
                    (widest.loc.x - more, first.loc.y),
                    (widest.loc.x - more + w, last.loc.y + last.size.h),
                ),
                radius: (w - first.size.w) / 2,
            };
            let fits = |row: &Rectangle<i32, Logical>| {
                (row.loc.y..row.loc.y + row.size.h).all(|y| {
                    let inset = shape.inset(y - shape.rect.loc.y);
                    row.loc.x == shape.rect.loc.x + inset && row.size.w == w - inset * 2
                })
            };
            rows.iter().all(fits).then_some(shape)
        })
    }
}

/// Porcelain: finds the rounded rects that `rects` (not overlapping) make up.
///
/// A region has only whole pixels, so drawing it as it is gives jagged corners. `None` if it is of
/// some other shape.
pub fn rounded_rects(rects: &[Rectangle<i32, Logical>]) -> Option<Vec<RoundedRect>> {
    let mut rects = rects.to_vec();
    rects.sort_by_key(|rect| (rect.loc.y, rect.loc.x));
    let mut stacks: Vec<Vec<Rectangle<i32, Logical>>> = Vec::new();
    for rect in rects {
        let below = stacks.iter_mut().find(|stack| {
            stack.last().is_some_and(|last| {
                last.loc.y + last.size.h == rect.loc.y
                    && last.loc.x < rect.loc.x + rect.size.w
                    && rect.loc.x < last.loc.x + last.size.w
            })
        });
        match below {
            Some(stack) => stack.push(rect),
            None => stacks.push(vec![rect]),
        }
    }
    stacks
        .iter()
        .map(|rows| RoundedRect::from_rows(rows))
        .collect()
}

impl TransformedRegion {
    /// Porcelain: the region of only one shape, the shape itself and its corner radius.
    pub fn only(&self, shape: RoundedRect) -> (Self, Rectangle<f64, Logical>, f64) {
        let region = Self {
            rects: Arc::new(vec![shape.rect]),
            shapes: None,
            ..*self
        };
        let mut rect = shape.rect.to_f64().upscale(self.scale);
        rect.loc += self.offset;
        let radius = f64::from(shape.radius) * f64::min(self.scale.x, self.scale.y);
        (region, rect, radius)
    }

    /// Returns an iterator over the top-left and bottom-right corners of transformed rects.
    pub fn iter(&self) -> impl Iterator<Item = (Point<f64, Logical>, Point<f64, Logical>)> + '_ {
        self.rects.iter().map(|r| {
            // Here we start in a happy i32 world where everything lines up, and rectangle loc +
            // size is exactly equal to the adjacent rectangle's loc.
            //
            // Unfortunately, we're about to descend to the floating point hell. And we *really*
            // want adjacent rects to remain adjacent no matter what. So we'll convert our rects to
            // their extremities (rather than loc and size), and operate on those. Coordinates from
            // adjacent rects will undergo exactly the same floating point operations, so when
            // they're ultimately rounded to physical pixels, they will remain adjacent.
            let r = r.to_f64();

            let mut a = r.loc;
            // f64 is enough to represent this i32 addition exactly.
            let mut b = r.loc + r.size.to_point();

            a = a.upscale(self.scale);
            b = b.upscale(self.scale);

            a += self.offset;
            b += self.offset;

            (a, b)
        })
    }

    /// Intersects damage with this subregion.
    pub fn filter_damage(
        &self,
        // Same coordinate space as self.iter().
        crop: Rectangle<f64, Logical>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        filtered: &mut Vec<Rectangle<i32, Physical>>,
    ) {
        let scale = dst.size.to_f64() / crop.size;

        let cs = crop.size.to_point();

        for (mut a, mut b) in self.iter() {
            // Convert to dst-relative.
            a -= crop.loc;
            b -= crop.loc;

            // Intersect with crop.
            let ia = Point::new(f64::max(a.x, 0.), f64::max(a.y, 0.));
            let ib = Point::new(f64::min(b.x, cs.x), f64::min(b.y, cs.y));
            if ib.x <= ia.x || ib.y <= ia.y {
                // No intersection.
                continue;
            }

            // Round extremities to physical pixels, ensuring that adjacent rectangles stay adjacent
            // at fractional scales.
            let ia = ia.to_physical_precise_round(scale);
            let ib = ib.to_physical_precise_round(scale);

            let r = Rectangle::from_extremities(ia, ib);

            // Intersect with each damage rect.
            for d in damage {
                if let Some(intersection) = r.intersection(*d) {
                    filtered.push(intersection);
                }
            }
        }
    }
}

pub fn region_to_non_overlapping_rects(
    region: &RegionAttributes,
    output: &mut Vec<Rectangle<i32, Logical>>,
) {
    let _span = tracy_client::span!("region_to_non_overlapping_rects");

    output.clear();

    // Collect all unique Y coordinates.
    let ys = BTreeSet::from_iter(
        region
            .rects
            .iter()
            .flat_map(|(_, r)| [r.loc.y, r.loc.y + r.size.h]),
    );

    let mut ys = ys.into_iter();
    let Some(mut lo) = ys.next() else {
        // The region was empty.
        return;
    };

    // Sorted list of non-overlapping [start, end) tuples.
    let mut spans = Vec::<(i32, i32)>::new();

    // Iterate over Y bands.
    for hi in ys {
        spans.clear();

        'region: for (kind, r) in &region.rects {
            // Skip rects that don't overlap with the Y band.
            if hi <= r.loc.y || r.loc.y + r.size.h <= lo {
                continue;
            }

            let mut x1 = r.loc.x;
            let mut x2 = r.loc.x + r.size.w;
            if x1 == x2 {
                // Empty rect.
                continue;
            }

            match *kind {
                RectangleKind::Add => {
                    // Iterate over existing spans backwards.
                    for i in (0..spans.len()).rev() {
                        let (start, end) = spans[i];

                        // New span is to the right.
                        if end < x1 {
                            spans.insert(i + 1, (x1, x2));
                            continue 'region;
                        }

                        // New span is to the left.
                        if x2 < start {
                            continue;
                        }

                        // New span overlaps this span; merge them.
                        spans.remove(i);
                        x1 = min(x1, start);
                        x2 = max(x2, end);
                    }

                    spans.insert(0, (x1, x2));
                }
                RectangleKind::Subtract => {
                    // Iterate over existing spans backwards.
                    for i in (0..spans.len()).rev() {
                        let (start, end) = spans[i];

                        // Subtract span is to the right.
                        if end <= x1 {
                            continue 'region;
                        }

                        // Subtract span is to the left.
                        if x2 <= start {
                            continue;
                        }

                        // Subtract span overlaps this span.
                        spans.remove(i);
                        if x2 < end {
                            spans.insert(i, (x2, end));
                        }
                        if start < x1 {
                            spans.insert(i, (start, x1));
                        }
                    }
                }
            }
        }

        for (x1, x2) in spans.drain(..) {
            output.push(Rectangle::from_extremities((x1, lo), (x2, hi)));
        }

        lo = hi;
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use insta::assert_snapshot;
    use proptest::prelude::*;
    use smithay::utils::{Logical, Point, Rectangle, Size};
    use smithay::wayland::compositor::{RectangleKind, RegionAttributes};

    use super::{region_to_non_overlapping_rects, rounded_rects, RoundedRect};

    #[allow(clippy::type_complexity)]
    fn check(rects: &[(RectangleKind, (i32, i32, i32, i32))]) -> String {
        let region = RegionAttributes {
            rects: rects
                .iter()
                .map(|(kind, (x1, y1, x2, y2))| {
                    (*kind, Rectangle::from_extremities((*x1, *y1), (*x2, *y2)))
                })
                .collect(),
        };
        let mut output = Vec::new();
        region_to_non_overlapping_rects(&region, &mut output);
        let mut s = String::new();
        for r in &output {
            let x1 = r.loc.x;
            let y1 = r.loc.y;
            let x2 = x1 + r.size.w;
            let y2 = y1 + r.size.h;
            writeln!(s, "{x1:2} {y1:2} - {x2:2} {y2:2}").unwrap();
        }
        s
    }

    #[test]
    fn test_region_to_non_overlapping_rects() {
        use RectangleKind::*;

        // empty_region
        assert_snapshot!(check(&[]), @"");

        // single_rectangle
        assert_snapshot!(check(&[(Add, (0, 0, 10, 10))]), @" 0  0 - 10 10");

        // empty_rectangle
        assert_snapshot!(check(&[(Add, (0, 0, 0, 1))]), @"");
        assert_snapshot!(check(&[(Add, (0, 0, 1, 0))]), @"");

        // two_non_overlapping
        assert_snapshot!(
            check(&[(Add, (0, 0, 5, 10)), (Add, (7, 0, 12, 10))]),
            @"
        0  0 -  5 10
        7  0 - 12 10
        "
        );

        // two_overlapping
        assert_snapshot!(
            check(&[(Add, (0, 0, 10, 10)), (Add, (5, 5, 15, 15))]),
            @"
        0  0 - 10  5
        0  5 - 15 10
        5 10 - 15 15
        "
        );

        // subtraction
        assert_snapshot!(
            check(&[(Add, (0, 0, 20, 20)), (Subtract, (5, 5, 15, 15))]),
            @"
         0  0 - 20  5
         0  5 -  5 15
        15  5 - 20 15
         0 15 - 20 20
        "
        );

        // adjacent_rectangles
        assert_snapshot!(
            check(&[(Add, (0, 0, 10, 10)), (Add, (10, 0, 20, 10))]),
            @" 0  0 - 20 10"
        );
    }

    #[test]
    fn rounded_rects_are_found_in_regions() {
        let shape = |x, y, w, h, radius| RoundedRect {
            rect: Rectangle::new((x, y).into(), (w, h).into()),
            radius,
        };
        let rows = |shape: RoundedRect| {
            (0..shape.rect.size.h).filter_map(move |row| {
                let inset = shape.inset(row);
                let w = shape.rect.size.w - inset * 2;
                (w > 0).then(|| {
                    let loc = shape.rect.loc + Point::from((inset, row));
                    Rectangle::new(loc, (w, 1).into())
                })
            })
        };

        // Two side by side, a pill, and a plain rect.
        let shapes = [
            shape(0, 0, 138, 60, 16),
            shape(150, 0, 138, 60, 16),
            shape(0, 72, 288, 36, 18),
            shape(0, 120, 50, 20, 0),
        ];
        let rects: Vec<_> = shapes.into_iter().flat_map(rows).collect();
        assert_eq!(rounded_rects(&rects), Some(shapes.to_vec()));

        // Something else.
        let mut other = rects.clone();
        other[3].size.w -= 5;
        assert_eq!(rounded_rects(&other), None);
    }

    proptest! {
        #[test]
        fn non_overlapping_output(
            rects in proptest::collection::vec(
                (
                    prop_oneof![Just(RectangleKind::Add), Just(RectangleKind::Subtract)],
                    (0..20i32, 0..20i32, 0..20i32, 0..20i32),
                ),
                1..10,
            )
        ) {
            let region = RegionAttributes {
                rects: rects
                    .into_iter()
                    .map(|(kind, (x, y, w, h))| {
                        (kind, Rectangle::new(Point::new(x, y), Size::new(w, h)))
                    })
                    .collect(),
            };

            let mut output: Vec<Rectangle<i32, Logical>> = Vec::new();
            region_to_non_overlapping_rects(&region, &mut output);

            for i in 0..output.len() {
                prop_assert!(!output[i].is_empty());

                // Verify no pair of output rectangles overlaps.
                for j in (i + 1)..output.len() {
                    prop_assert!(
                        !output[i].overlaps(output[j]),
                        "rectangles overlap: {:?} and {:?}",
                        output[i],
                        output[j],
                    );
                }
            }
        }
    }
}
