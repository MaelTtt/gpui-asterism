//! How a table is drawn and sorted.

use std::rc::Rc;

use asterism_tokens::Tokens;
use gpui::{App, SharedString, Window};

use crate::components::astryx_values;

/// Row density controlling cell padding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

astryx_values!(TableDensity {
    Compact => "compact",
    Balanced => "balanced",
    Spacious => "spacious",
});

impl TableDensity {
    pub(super) const fn padding_block(self, t: &Tokens) -> f32 {
        match self {
            Self::Compact => t.space.s1,
            Self::Balanced => t.space.s2,
            Self::Spacious => t.space.s3,
        }
    }

    pub(super) const fn padding_inline(self, t: &Tokens) -> f32 {
        match self {
            Self::Compact => t.space.s2,
            Self::Balanced => t.space.s3,
            Self::Spacious => t.space.s4,
        }
    }
}

/// Divider style rendered between cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableDividers {
    #[default]
    Rows,
    Columns,
    Grid,
    None,
}

astryx_values!(TableDividers {
    Rows => "rows",
    Columns => "columns",
    Grid => "grid",
    None => "none",
});

impl TableDividers {
    pub(super) const fn has_rows(self) -> bool {
        matches!(self, Self::Rows | Self::Grid)
    }

    pub(super) const fn has_columns(self) -> bool {
        matches!(self, Self::Columns | Self::Grid)
    }
}

/// The indent a tree table steps each level by (`useTableTreeData`'s
/// `indent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableTreeIndent {
    Sm,
    #[default]
    Md,
    Lg,
}

astryx_values!(TableTreeIndent {
    Sm => "sm",
    Md => "md",
    Lg => "lg",
});

impl TableTreeIndent {
    pub(super) const fn step(self, t: &Tokens) -> f32 {
        match self {
            Self::Sm => t.space.s3,
            Self::Md => t.space.s4,
            Self::Lg => t.space.s6,
        }
    }
}

/// Vertical alignment for body row cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableVerticalAlign {
    #[default]
    Middle,
    Top,
    Bottom,
}

astryx_values!(TableVerticalAlign {
    Middle => "middle",
    Top => "top",
    Bottom => "bottom",
});

/// How cell text behaves when it exceeds the column width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableTextOverflow {
    #[default]
    Wrap,
    Truncate,
}

astryx_values!(TableTextOverflow {
    Wrap => "wrap",
    Truncate => "truncate",
});

/// Horizontal alignment for a column's header and body cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableColumnAlign {
    #[default]
    Start,
    Center,
    End,
}

astryx_values!(TableColumnAlign {
    Start => "start",
    Center => "center",
    End => "end",
});

/// Sort direction for a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableSortDirection {
    Ascending,
    Descending,
}

astryx_values!(TableSortDirection {
    Ascending => "ascending",
    Descending => "descending",
});

/// One active column sort entry.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableSortEntry {
    pub sort_key: SharedString,
    pub direction: TableSortDirection,
}

impl TableSortEntry {
    pub fn new(sort_key: impl Into<SharedString>, direction: TableSortDirection) -> Self {
        Self {
            sort_key: sort_key.into(),
            direction,
        }
    }

    pub fn ascending(sort_key: impl Into<SharedString>) -> Self {
        Self::new(sort_key, TableSortDirection::Ascending)
    }

    pub fn descending(sort_key: impl Into<SharedString>) -> Self {
        Self::new(sort_key, TableSortDirection::Descending)
    }
}

pub(super) type SortHandler = Rc<dyn Fn(&[TableSortEntry], &mut Window, &mut App)>;

/// Computes the next sort state on click / keyboard activation (`useTableSortable.tsx`).
pub(super) fn next_sort_state(
    current: &[TableSortEntry],
    sort_key: &SharedString,
    allow_unsorted: bool,
    multi_sort: bool,
    shift: bool,
) -> Vec<TableSortEntry> {
    let next_dir = |dir: Option<TableSortDirection>| match dir {
        None => Some(TableSortDirection::Ascending),
        Some(TableSortDirection::Ascending) => Some(TableSortDirection::Descending),
        Some(TableSortDirection::Descending) => {
            if allow_unsorted {
                None
            } else {
                Some(TableSortDirection::Ascending)
            }
        }
    };

    if multi_sort && shift {
        let mut next = current.to_vec();
        if let Some(idx) = next.iter().position(|e| &e.sort_key == sort_key) {
            match next_dir(Some(next[idx].direction)) {
                Some(dir) => next[idx].direction = dir,
                None => {
                    next.remove(idx);
                }
            }
        } else {
            next.push(TableSortEntry::ascending(sort_key.clone()));
        }
        next
    } else {
        let current_dir = current
            .iter()
            .find(|e| &e.sort_key == sort_key)
            .map(|e| e.direction);
        match next_dir(current_dir) {
            Some(dir) => vec![TableSortEntry::new(sort_key.clone(), dir)],
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_cycle_and_multi_sort() {
        let k_name: SharedString = "name".into();
        let k_age: SharedString = "age".into();

        // Single sort with allow_unsorted = true: none -> asc -> desc -> none
        let s1 = next_sort_state(&[], &k_name, true, false, false);
        assert_eq!(s1, vec![TableSortEntry::ascending("name")]);
        let s2 = next_sort_state(&s1, &k_name, true, false, false);
        assert_eq!(s2, vec![TableSortEntry::descending("name")]);
        let s3 = next_sort_state(&s2, &k_name, true, false, false);
        assert!(s3.is_empty());

        // Single sort with allow_unsorted = false: desc -> asc
        let s4 = next_sort_state(&s2, &k_name, false, false, false);
        assert_eq!(s4, vec![TableSortEntry::ascending("name")]);

        // Multi-sort with Shift+click appends secondary key and toggles in place
        let m1 = next_sort_state(&s1, &k_age, true, true, true);
        assert_eq!(
            m1,
            vec![
                TableSortEntry::ascending("name"),
                TableSortEntry::ascending("age"),
            ]
        );
        let m2 = next_sort_state(&m1, &k_age, true, true, true);
        assert_eq!(
            m2,
            vec![
                TableSortEntry::ascending("name"),
                TableSortEntry::descending("age"),
            ]
        );
        let m3 = next_sort_state(&m2, &k_age, true, true, true);
        assert_eq!(m3, vec![TableSortEntry::ascending("name")]);
    }
}
