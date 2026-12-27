//! The rectangle of a subject and a crop that holds it. An [`Area`] says where the subject is in
//! the picture (pixels, 0 at the top left, + is down); from a picture of any aspect ratio this
//! chooses a rectangle [`Rect`] of the wanted aspect ratio (a small window or a thumbnail).
//!
//! The rectangle of the subject with a [`MARGIN`] around it is widened to the wanted aspect ratio
//! (the side that is too short grows), centred on the subject, and moved to stay inside the
//! picture. Its size is at least [`MIN_SHARE`] of the largest rectangle of that aspect ratio in the
//! picture (and the caller's own minimum), and at most that largest rectangle.
//! **If the subject does not fit even in the largest rectangle**, that size is used, because
//! nothing is drawn outside the picture. A subject made of points ([`Subject::points`], such as a
//! group of animals) is then cropped where the most points fall, since the centre of a scattered
//! group can be empty. A subject without points is cropped around its centre, where its focus is.

/// A rectangle in the picture (pixels; 0 at the top left, + is right and down).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Area {
    /// The rectangle around a disc with the centre (`x`, `y`) and the radius `r`.
    #[must_use]
    pub fn circle(x: f32, y: f32, r: f32) -> Self {
        let r = r.abs();
        Self {
            left: x - r,
            top: y - r,
            right: x + r,
            bottom: y + r,
        }
    }

    /// The rectangle around both.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// The centre and spread of a set of points: from the centroid, [`SPREAD`] standard deviations
    /// in each direction, so that one straggler does not stretch it. Each point counts as a disc of
    /// radius `radius`. None without points.
    #[must_use]
    pub fn gathered(points: &[(f32, f32)], radius: f32) -> Option<Self> {
        if points.is_empty() {
            return None;
        }
        let n = f32::from(u16::try_from(points.len()).unwrap_or(u16::MAX));
        let (sx, sy) = points.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        let (mx, my) = (sx / n, sy / n);
        let (vx, vy) = points.iter().fold((0.0, 0.0), |(a, b), (x, y)| {
            (a + (x - mx) * (x - mx), b + (y - my) * (y - my))
        });
        let (dx, dy) = ((vx / n).sqrt() * SPREAD + radius, (vy / n).sqrt() * SPREAD + radius);
        Some(Self {
            left: mx - dx,
            top: my - dy,
            right: mx + dx,
            bottom: my + dy,
        })
    }

    /// Multiplies the coordinates by `k`, then moves the origin to (`x`, `y`): the same place in a
    /// picture that was resized and cropped.
    #[must_use]
    pub fn within(self, k: f32, x: f32, y: f32) -> Self {
        Self {
            left: self.left * k - x,
            top: self.top * k - y,
            right: self.right * k - x,
            bottom: self.bottom * k - y,
        }
    }

    fn valid(self) -> bool {
        [self.left, self.top, self.right, self.bottom]
            .iter()
            .all(|v| v.is_finite())
            && self.right >= self.left
            && self.bottom >= self.top
    }
}

/// The subject: the rectangle around it, and its points (the centre of each member of a group;
/// empty for a single object).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subject {
    pub area: Option<Area>,
    pub points: Vec<(f32, f32)>,
}

impl Subject {
    /// A subject with a rectangle only (a single object).
    #[must_use]
    pub fn of(area: Area) -> Self {
        Self {
            area: Some(area),
            points: Vec::new(),
        }
    }

    /// Joins two subjects: the rectangle around both, and the points of both (up to
    /// [`MAX_POINTS`]).
    pub fn merge(&mut self, other: Self) {
        self.area = match (self.area, other.area) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        };
        let room = MAX_POINTS.saturating_sub(self.points.len());
        self.points.extend(other.points.into_iter().take(room));
    }
}

/// The largest number of points in a subject (the search for the place with the most points takes
/// the square of this).
pub const MAX_POINTS: usize = 600;

/// The spread of a set of points, in standard deviations.
pub const SPREAD: f32 = 1.5;

/// The rectangle to crop (pixels; the top left corner, the width and the height).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// Whether `area` is inside the rectangle (allowing `slack` pixels).
    #[must_use]
    pub fn contains(self, area: Area, slack: f32) -> bool {
        self.x <= area.left + slack
            && self.y <= area.top + slack
            && self.x + self.width >= area.right - slack
            && self.y + self.height >= area.bottom - slack
    }

    /// Grows the rectangle `k` times around its centre and keeps it inside a picture of `width` ×
    /// `height` (a side that would leave the picture ends at its edge, so the aspect ratio can
    /// change).
    #[must_use]
    pub fn padded(self, k: f32, width: f32, height: f32) -> Self {
        let (cx, cy) = (self.x + self.width / 2.0, self.y + self.height / 2.0);
        let (w, h) = ((self.width * k).min(width), (self.height * k).min(height));
        Self {
            // (`min` and `max` instead of `clamp`, which panics when a side is not a number)
            x: (cx - w / 2.0).min(width - w).max(0.0),
            y: (cy - h / 2.0).min(height - h).max(0.0),
            width: w,
            height: h,
        }
    }
}

/// The margin around the subject, on each side, as a fraction of its longer side.
pub const MARGIN: f32 = 0.12;
/// The smallest crop, as a fraction of the largest rectangle of that aspect ratio in the picture
/// (so that some of the surroundings show even around a very small subject).
pub const MIN_SHARE: f32 = 0.4;
/// The height that is centred when the subject is unknown (a fraction of the picture height; the
/// subject is assumed to sit a little low).
pub const FALLBACK_Y: f32 = 0.6;

/// Chooses a rectangle of the aspect ratio `aspect` (width / height) that holds `subject` with its
/// margin in a picture of `width` × `height`. The width is at least the larger of `min_width` and
/// [`MIN_SHARE`] of the largest rectangle of that aspect ratio in the picture. The rectangle is
/// centred on the subject and moved to stay inside the picture. If the subject does not fit, the
/// largest rectangle is placed where the most points fall (without points, on the centre of the
/// subject). Without a valid subject, the largest rectangle is centred across, and at
/// [`FALLBACK_Y`] down.
#[must_use]
pub fn frame_around(subject: &Subject, width: f32, height: f32, aspect: f32, min_width: f32) -> Rect {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    // The width of the largest rectangle of that aspect ratio in the picture
    let largest = if width / height > aspect {
        height * aspect
    } else {
        width
    };
    let floor = (largest * MIN_SHARE).max(min_width).min(largest);
    let place = |cx: f32, cy: f32, w: f32| {
        let h = w / aspect;
        Rect {
            x: (cx - w / 2.0).clamp(0.0, (width - w).max(0.0)),
            y: (cy - h / 2.0).clamp(0.0, (height - h).max(0.0)),
            width: w,
            height: h,
        }
    };
    match subject.area.filter(|a| a.valid()) {
        Some(a) => {
            let pad = MARGIN * (a.right - a.left).max(a.bottom - a.top);
            let (sw, sh) = (a.right - a.left + 2.0 * pad, a.bottom - a.top + 2.0 * pad);
            let need = sw.max(sh * aspect);
            let (cx, cy) = (f32::midpoint(a.left, a.right), f32::midpoint(a.top, a.bottom));
            let middle = place(cx, cy, need.clamp(floor, largest));
            if need <= largest {
                return middle;
            }
            // Too large: the place with the most points, trying each point and the centre of the
            // subject as the centre (of equal counts, the place closest to the centre of the
            // subject)
            subject
                .points
                .iter()
                .filter(|p| p.0.is_finite() && p.1.is_finite())
                .map(|&(x, y)| place(x, y, largest))
                .chain(std::iter::once(middle))
                .map(|r| {
                    (
                        count(r, &subject.points),
                        -(r.x + r.width / 2.0 - cx).hypot(r.y + r.height / 2.0 - cy),
                        r,
                    )
                })
                .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
                .map_or(middle, |(_, _, r)| r)
        }
        None => place(width / 2.0, height * FALLBACK_Y, largest),
    }
}

/// The number of points in the rectangle `r`.
#[must_use]
pub fn count(r: Rect, points: &[(f32, f32)]) -> usize {
    points
        .iter()
        .filter(|&&(x, y)| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
        .count()
}
