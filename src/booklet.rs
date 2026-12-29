//! Imposition: booklet pages placed two on a sheet so that after printing,
//! folding in half and stapling they come in order.

/// Left and right page of every printed side: front and back of the first
/// sheet, front and back of the second… `None` is an empty page added at the end.
pub fn sides(n: usize, rtl: bool) -> Vec<[Option<usize>; 2]> {
    let all = n.next_multiple_of(4);
    let real = |i: usize| (i < n).then_some(i);
    (0..all / 2)
        .map(|s| {
            let (low, high) = (real(s), real(all - 1 - s));
            // On the front of a sheet the earlier page lies on the right, on the back on the left.
            if s.is_multiple_of(2) != rtl {
                [high, low]
            } else {
                [low, high]
            }
        })
        .collect()
}

/// Sheets of paper needed for `n` pages.
pub fn papers(n: usize) -> usize {
    n.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_booklet_reads_in_order() {
        assert_eq!(sides(4, false), [[Some(3), Some(0)], [Some(1), Some(2)]]);
        assert_eq!(sides(4, true), [[Some(0), Some(3)], [Some(2), Some(1)]]);
        assert_eq!(
            sides(6, false),
            [
                [None, Some(0)],
                [Some(1), None],
                [Some(5), Some(2)],
                [Some(3), Some(4)]
            ]
        );
        for n in 1..40 {
            for rtl in [false, true] {
                let s = sides(n, rtl);
                assert_eq!(s.len(), papers(n) * 2);
                // Folding: the left half of an open booklet shows the back of one sheet, the right one the front of the next.
                let mut seen: Vec<usize> = s.iter().flatten().flatten().copied().collect();
                seen.sort();
                assert_eq!(seen, (0..n).collect::<Vec<_>>());
                // Two pages of the same sheet on the same side of the fold are neighbours in the booklet.
                for p in s.chunks(2) {
                    let pair = |a: Option<usize>, b: Option<usize>| {
                        if let (Some(a), Some(b)) = (a, b) {
                            a.abs_diff(b) == 1
                        } else {
                            true
                        }
                    };
                    assert!(
                        pair(p[0][0], p[1][1]) && pair(p[0][1], p[1][0]),
                        "{n} {rtl}"
                    );
                }
            }
        }
    }
}
