//! A filter while it is edited, which may lack an operator or a value.

use gpui::SharedString;
use jiff::civil::{Date, Time};

use super::config::{
    PowerSearchConfig, PowerSearchField, PowerSearchFilter, PowerSearchInput, PowerSearchOperator,
    PowerSearchValue,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Draft {
    /// Tells it from the other filters of its editor.
    pub(super) id: u64,
    pub(super) field: SharedString,
    pub(super) operator: Option<SharedString>,
    pub(super) value: Option<PowerSearchValue>,
    /// The filters of a group.
    pub(super) filters: Vec<Draft>,
    /// The part of a date and time chosen before the other.
    pub(super) date: Option<Date>,
    pub(super) time: Option<Time>,
    /// Whether its field holds text it could not read.
    pub(super) is_rejected: bool,
    /// Whether its number was deleted and no other typed.
    pub(super) is_blank: bool,
}

impl Draft {
    /// A filter of `field` with the operator it starts with.
    pub(super) fn start(field: &PowerSearchField, id: u64) -> Self {
        Self {
            id,
            field: field.key.clone(),
            operator: field.starting_operator().map(|o| o.key.clone()),
            ..Self::default()
        }
    }

    /// `filter` with the filters in it, numbered on from `next`.
    pub(super) fn of(filter: PowerSearchFilter, next: &mut u64) -> Self {
        *next += 1;
        let id = *next;
        let (value, filters) = match filter.value {
            PowerSearchValue::Nested(filters) => {
                let filters = filters.into_iter().map(|f| Self::of(f, next));
                (None, filters.collect())
            }
            value => (Some(value), Vec::new()),
        };
        Self {
            id,
            field: filter.field,
            operator: Some(filter.operator),
            value,
            filters,
            ..Self::default()
        }
    }

    pub(super) fn its_operator<'a>(
        &self,
        config: &'a PowerSearchConfig,
    ) -> Option<&'a PowerSearchOperator> {
        config.operator(&self.field, self.operator.as_ref()?)
    }

    pub(super) fn is_group(&self, config: &PowerSearchConfig) -> bool {
        let operator = self.its_operator(config);
        operator.is_some_and(|o| matches!(o.input, PowerSearchInput::Nested))
    }

    /// Compares with `operator` from now on; a value of the same kind stays.
    pub(super) fn compare(&mut self, operator: &PowerSearchOperator, config: &PowerSearchConfig) {
        let last = self.its_operator(config);
        if !last.is_some_and(|last| last.input.is_same_kind(&operator.input)) {
            self.value = None;
            self.filters.clear();
            (self.date, self.time) = (None, None);
        }
        (self.is_rejected, self.is_blank) = (false, false);
        self.operator = Some(operator.key.clone());
    }

    /// The filter it makes, once nothing is missing.
    pub(super) fn complete(&self, config: &PowerSearchConfig) -> Option<PowerSearchFilter> {
        let operator = self.operator.clone()?;
        let value = match self.its_operator(config).map(|o| &o.input) {
            Some(PowerSearchInput::Empty) => PowerSearchValue::Empty,
            Some(PowerSearchInput::Nested) => {
                let filters = self.filters.iter().map(|draft| draft.complete(config));
                let filters: Vec<_> = filters.collect::<Option<_>>()?;
                (!filters.is_empty()).then_some(PowerSearchValue::Nested(filters))?
            }
            _ => self.value.clone()?,
        };
        Some(PowerSearchFilter::new(self.field.clone(), operator, value))
    }

    pub(super) fn holds_rejected(&self) -> bool {
        self.is_rejected || self.is_blank || self.filters.iter().any(Self::holds_rejected)
    }

    /// The filter `path` leads to through the groups.
    pub(super) fn at(&mut self, path: &[usize]) -> Option<&mut Self> {
        path.iter()
            .try_fold(self, |draft, index| draft.filters.get_mut(*index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> PowerSearchConfig {
        PowerSearchConfig::new([
            PowerSearchField::string("title", "Title"),
            PowerSearchField::boolean("done", "Done"),
            PowerSearchField::new(
                "group",
                "Group",
                [
                    PowerSearchOperator::new("all", "All of", PowerSearchInput::Nested),
                    PowerSearchOperator::new("any", "Any of", PowerSearchInput::Nested),
                ],
            ),
        ])
    }

    #[test]
    fn a_value_of_the_same_kind_outlives_its_operator() {
        let config = config();
        let title = config.field("title").unwrap();
        let mut draft = Draft::start(title, 1);
        assert_eq!(draft.operator.as_deref(), Some("contains"));
        assert!(draft.complete(&config).is_none());
        draft.value = Some(PowerSearchValue::String("fix".into()));
        draft.compare(title.operator("is").unwrap(), &config);
        let value = PowerSearchValue::String("fix".into());
        assert_eq!(
            draft.complete(&config),
            Some(PowerSearchFilter::new("title", "is", value))
        );
        let empty = PowerSearchOperator::new("none", "is empty", PowerSearchInput::Empty);
        draft.compare(&empty, &config);
        assert!(draft.value.is_none());
    }

    #[test]
    fn a_group_waits_for_each_of_its_filters() {
        let config = config();
        let mut group = Draft::start(config.field("group").unwrap(), 1);
        assert!(group.is_group(&config));
        assert!(group.complete(&config).is_none());
        group
            .filters
            .push(Draft::start(config.field("done").unwrap(), 2));
        group
            .filters
            .push(Draft::start(config.field("title").unwrap(), 3));
        assert!(group.complete(&config).is_none());
        group.at(&[1]).unwrap().value = Some(PowerSearchValue::String("x".into()));
        let filter = group.complete(&config).unwrap();
        let PowerSearchValue::Nested(filters) = &filter.value else {
            panic!("not a group: {filter:?}");
        };
        assert_eq!(filters.len(), 2);
        assert_eq!(filters[0].value, PowerSearchValue::Empty);
        assert!(group.at(&[1, 0]).is_none());

        let mut next = 0;
        let again = Draft::of(filter.clone(), &mut next);
        assert_eq!(again.filters[1].id, 3);
        assert_eq!(again.complete(&config), Some(filter));
    }
}
