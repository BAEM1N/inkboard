//! Conservative recognition for a single pen stroke.
use crate::*;
type Pt = (f32, f32);
fn dist(a: Pt, b: Pt) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn detect(p: &[Pt]) -> Option<(Tool, Pt, Pt)> {
    let &start = p.first()?;
    let end = *p.last()?;
    let mut lo = start;
    let mut hi = start;
    for &(x, y) in p {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    let size = w.max(h);
    if size < 35. || p.len() < 5 {
        return None;
    }
    let length = p.windows(2).map(|v| dist(v[0], v[1])).sum::<f32>();
    if dist(start, end) < size * 0.23 && w.min(h) > 16. {
        if !(1.35 * (w + h)..2.45 * (w + h)).contains(&length) {
            return None;
        }
        let pts: Vec<_> = p
            .iter()
            .map(|&(x, y)| ((x - lo.0) * 2. / w - 1., (y - lo.1) * 2. / h - 1.))
            .collect();
        let mut quadrants = 0;
        let mut corners = 0;
        let (mut ellipse, mut rect) = (0., 0.);
        for &(x, y) in &pts {
            let bit = 1 << ((x > 0.) as i32 + 2 * (y > 0.) as i32);
            quadrants |= bit;
            if x.abs().min(y.abs()) > 0.76 {
                corners |= bit;
            }
            ellipse += (x.hypot(y) - 1.).abs();
            rect += 1. - x.abs().max(y.abs());
        }
        if quadrants != 15 {
            return None;
        }
        if corners == 15 && rect < 0.13 * p.len() as f32 {
            return Some((Tool::Rect, lo, hi));
        }
        if ellipse < 0.12 * p.len() as f32 {
            return Some((Tool::Ellipse, lo, hi));
        }
        return None;
    }
    // Shaft, tip, one wing, tip again and opposite wing.
    let (i, &tip) = p
        .iter()
        .enumerate()
        .max_by(|a, b| dist(start, *a.1).total_cmp(&dist(start, *b.1)))?;
    let d = dist(start, tip);
    if i < 1
        || i + 3 >= p.len()
        || d < 40.
        || length > 2.6 * d
        || p[..i].iter().any(|q| seg_dist(*q, start, tip) > d * 0.075)
    {
        return None;
    }
    let (dx, dy) = ((tip.0 - start.0) / d, (tip.1 - start.1) / d);
    let mut wings = [false; 2];
    for &(x, y) in &p[i + 1..] {
        let (x, y) = ((tip.0 - x) / d, (tip.1 - y) / d);
        let (back, side) = (x * dx + y * dy, x * dy - y * dx);
        if !(-0.03..0.5).contains(&back) || side.abs() > 0.36 {
            return None;
        }
        if back > 0.06 && side.abs() > 0.045 {
            wings[(side > 0.) as usize] = true;
        }
    }
    (wings == [true, true]).then_some((Tool::Arrow, start, tip))
}
pub fn apply(s: &mut Shape) {
    if let Some((tool, a, b)) = detect(&s.pts) {
        s.tool = tool;
        s.pts = vec![a, b];
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognition() {
        let oval: Vec<_> = (0..=40)
            .map(|i| {
                let t = i as f32 * std::f32::consts::TAU / 40.;
                (55. * t.cos(), 42. * t.sin())
            })
            .collect();
        assert_eq!(detect(&oval).unwrap().0, Tool::Ellipse);
        assert_eq!(
            detect(&[(0., 0.), (90., 1.), (91., 62.), (0., 60.), (2., 1.)])
                .unwrap()
                .0,
            Tool::Rect
        );
        assert_eq!(
            detect(&[
                (0., 0.),
                (50., 1.),
                (100., 0.),
                (80., 12.),
                (99., 1.),
                (80., -12.)
            ])
            .unwrap()
            .0,
            Tool::Arrow
        );
        assert!(detect(&[(0., 3.), (20., 9.), (30., -10.), (40., 0.), (45., 3.)]).is_none());
    }
}
