//! Validate an entire bounded transfer before accessing any user data.
//! The caller supplies a pinned kernel-owned four-level page-table root and a
//! checked table-entry reader. No huge pages or addresses outside the task's
//! configured lower-canonical aperture are accepted.
const PAGE: u64 = 4096;
const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
const PRESENT: u64 = 1;
const WRITE: u64 = 2;
const USER: u64 = 4;
const HUGE: u64 = 1 << 7;
pub const MAX_COPY: usize = PAGE as usize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub physical: u64,
    pub offset: usize,
    pub length: usize,
}
pub struct Plan {
    spans: [Span; 2],
    count: usize,
}
impl Plan {
    pub fn spans(&self) -> &[Span] {
        &self.spans[..self.count]
    }
}
pub fn resolve(
    root: u64,
    aperture: core::ops::Range<u64>,
    address: u64,
    length: usize,
    write: bool,
    mut entry: impl FnMut(u64, usize) -> Option<u64>,
) -> Option<Plan> {
    let mut plan = Plan {
        spans: [Span::default(); 2],
        count: 0,
    };
    // No pointer, page-table, or physical-memory access for an empty transfer.
    if length == 0 {
        return Some(plan);
    }
    let end = address.checked_add(length as u64)?;
    if length > MAX_COPY
        || root == 0
        || root & !ADDRESS != 0
        || aperture.start >= aperture.end
        || aperture.end > 1_u64 << 47
        || aperture.start % PAGE != 0
        || aperture.end % PAGE != 0
        || address < aperture.start
        || end > aperture.end
    {
        return None;
    }
    let mut done = 0;
    while done < length {
        let virtual_address = address + done as u64;
        let mut table = root;
        for (level, shift) in [39, 30, 21, 12].into_iter().enumerate() {
            let raw = entry(table, ((virtual_address >> shift) & 511) as usize)?;
            if raw & (PRESENT | USER) != PRESENT | USER
                || write && raw & WRITE == 0
                || level < 3 && raw & HUGE != 0
            {
                return None;
            }
            table = raw & ADDRESS;
            if table == 0 {
                return None;
            }
        }
        let offset = virtual_address % PAGE;
        let take = ((PAGE - offset) as usize).min(length - done);
        plan.spans[plan.count] = Span {
            physical: table + offset,
            offset: done,
            length: take,
        };
        plan.count += 1;
        done += take;
    }
    Some(plan)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::collections::BTreeMap;
    const BASE: u64 = 255 << 39;
    fn tables() -> BTreeMap<(u64, usize), u64> {
        BTreeMap::from([
            ((0x1000, 255), 0x2007),
            ((0x2000, 0), 0x3007),
            ((0x3000, 0), 0x4007),
            ((0x4000, 0), 0x5005),
            ((0x4000, 1), 0x6007),
            ((0x4000, 2), 0x7007),
        ])
    }
    fn plan(
        t: &BTreeMap<(u64, usize), u64>,
        address: u64,
        length: usize,
        write: bool,
    ) -> Option<Plan> {
        resolve(
            0x1000,
            BASE..BASE + 4 * PAGE,
            address,
            length,
            write,
            |table, index| t.get(&(table, index)).copied(),
        )
    }
    #[test]
    fn reads_and_writes_obey_all_levels() {
        let original = tables();
        assert_eq!(
            plan(&original, BASE + 17, 31, false).unwrap().spans(),
            &[Span {
                physical: 0x5011,
                offset: 0,
                length: 31
            }]
        );
        assert!(plan(&original, BASE, 1, true).is_none());
        for key in [(0x1000, 255), (0x2000, 0), (0x3000, 0), (0x4000, 1)] {
            for bit in [PRESENT, USER, WRITE] {
                let mut t = original.clone();
                *t.get_mut(&key).unwrap() &= !bit;
                assert!(plan(&t, BASE + PAGE, 1, true).is_none());
                assert_eq!(plan(&t, BASE + PAGE, 1, false).is_some(), bit == WRITE);
            }
        }
    }
    #[test]
    fn unaligned_cross_page_spans_and_full_preflight() {
        let t = tables();
        assert_eq!(
            plan(&t, BASE + 2 * PAGE - 3, 7, true).unwrap().spans(),
            &[
                Span {
                    physical: 0x6ffd,
                    offset: 0,
                    length: 3
                },
                Span {
                    physical: 0x7000,
                    offset: 3,
                    length: 4
                }
            ]
        );
        assert!(plan(&t, BASE + 3 * PAGE - 1, 2, true).is_none());
        assert!(plan(&t, BASE + PAGE - 1, 2, true).is_none());
        assert_eq!(
            plan(&t, BASE + PAGE, MAX_COPY, true).unwrap().spans().len(),
            1
        );
        assert_eq!(
            plan(&t, BASE + PAGE + 1, MAX_COPY, true)
                .unwrap()
                .spans()
                .len(),
            2
        );
    }
    #[test]
    fn invalid_ranges_and_tables_never_produce_a_plan() {
        let t = tables();
        for (address, length) in [
            (0, 1),
            (BASE - 1, 1),
            (BASE + 4 * PAGE, 1),
            (u64::MAX, 2),
            (1 << 47, 1),
            (BASE, MAX_COPY + 1),
        ] {
            assert!(plan(&t, address, length, false).is_none());
        }
        for root in [0, 0x1001, 1 << 63] {
            assert!(resolve(root, BASE..BASE + PAGE, BASE, 1, false, |_, _| Some(7)).is_none());
        }
        assert!(
            resolve(0x1000, BASE..BASE + PAGE + 1, BASE, 1, false, |_, _| Some(
                7
            ))
            .is_none()
        );
        assert!(
            resolve(
                0x1000,
                (1 << 47)..(1 << 47) + PAGE,
                1 << 47,
                1,
                false,
                |_, _| Some(7)
            )
            .is_none()
        );
    }
    #[test]
    fn huge_pages_rejected_leaf_pat_and_nx_are_allowed() {
        for key in [(0x1000, 255), (0x2000, 0), (0x3000, 0)] {
            let mut t = tables();
            *t.get_mut(&key).unwrap() |= HUGE;
            assert!(plan(&t, BASE + PAGE, 1, false).is_none());
        }
        let mut t = tables();
        *t.get_mut(&(0x4000, 1)).unwrap() |= HUGE | (1 << 63);
        assert!(plan(&t, BASE + PAGE, 1, true).is_some());
    }
    #[test]
    fn empty_copy_dereferences_nothing() {
        let p = resolve(0, 0..0, u64::MAX, 0, true, |_, _| {
            panic!("empty copy walked memory")
        })
        .unwrap();
        assert!(p.spans().is_empty());
    }
}
