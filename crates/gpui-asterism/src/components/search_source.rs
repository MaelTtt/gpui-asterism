//! Where a searching component gets its items, as Astryx's `SearchSource`
//! and `createStaticSource` (`Typeahead/types.ts`,
//! `Typeahead/createStaticSource.ts`).

use std::{
    pin::Pin,
    rc::Rc,
    task::{Context, Poll, Waker},
};

use gpui::{App, SharedString, Task, Window};

/// One item a [`SearchSource`] finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchableItem {
    pub(super) id: SharedString,
    pub(super) label: SharedString,
    pub(super) group: Option<SharedString>,
    pub(super) photo: Option<SharedString>,
    keywords: Vec<SharedString>,
}

impl SearchableItem {
    /// An item; `id` is unique in its source, and `label` is its text and
    /// accessible name.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            group: None,
            photo: None,
            keywords: Vec::new(),
        }
    }

    /// A picture of the item, a URL or a path, which the token of a
    /// [`PowerSearch`](crate::PowerSearch) filter shows.
    #[must_use]
    pub fn photo(mut self, photo: impl Into<SharedString>) -> Self {
        self.photo = Some(photo.into());
        self
    }

    /// The heading the item is listed under, as Astryx's
    /// `auxiliaryData.group`.
    #[must_use]
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// More words a fixed list of items finds this one by.
    #[must_use]
    pub fn keywords<K: Into<SharedString>>(
        mut self,
        keywords: impl IntoIterator<Item = K>,
    ) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// What identifies the item.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The item's text.
    pub fn label(&self) -> &SharedString {
        &self.label
    }
}

type Search = Rc<dyn Fn(&str, &mut Window, &mut App) -> Task<Vec<SearchableItem>>>;
/// Adds items to those a search in stages found so far.
pub(super) type Found = Rc<dyn Fn(Vec<SearchableItem>, &mut Window, &mut App)>;
pub(super) type StagedSearch =
    Rc<dyn Fn(&str, Found, &mut Window, &mut App) -> (Vec<SearchableItem>, Option<Task<()>>)>;

#[derive(Clone)]
pub(super) enum Source {
    Fixed(Rc<[SearchableItem]>),
    Search {
        search: Search,
        version: u64,
    },
    /// Finds some items at once, and maybe more until its task is over.
    Staged {
        search: StagedSearch,
        version: u64,
    },
}

impl Source {
    /// What tells this source from the one of another frame.
    fn version(&self) -> Option<u64> {
        match self {
            Self::Fixed(_) => None,
            Self::Search { version, .. } | Self::Staged { version, .. } => Some(*version),
        }
    }

    /// Whether it finds what `last`, of an earlier frame, did.
    pub(super) fn continues(&self, last: &Self) -> bool {
        self.version().is_some() && self.version() == last.version()
    }
}

/// Where a searching component gets its items: a fixed list, or a search of
/// your own that may take a while.
///
/// ```no_run
/// # use gpui_asterism::*;
/// let fixed = SearchSource::new([
///     SearchableItem::new("home", "Home"),
///     SearchableItem::new("settings", "Settings").keywords(["preferences"]),
/// ]);
/// let remote = SearchSource::search(|query, _, cx| {
///     let query = query.to_owned();
///     cx.background_spawn(async move { vec![SearchableItem::new("hit", query)] })
/// });
/// ```
#[derive(Clone)]
pub struct SearchSource(pub(super) Source);

impl SearchSource {
    /// A fixed list, all shown until something is typed, then those whose
    /// label or [`keywords`](SearchableItem::keywords) contain it, in any
    /// case.
    pub fn new(items: impl IntoIterator<Item = SearchableItem>) -> Self {
        Self(Source::Fixed(items.into_iter().collect()))
    }

    /// Runs `search` with the text typed, and with `""` for what shows
    /// before anything is. A newer search drops the task of the one before
    /// it, which cancels it.
    pub fn search(
        search: impl Fn(&str, &mut Window, &mut App) -> Task<Vec<SearchableItem>> + 'static,
    ) -> Self {
        Self(Source::Search {
            search: Rc::new(search),
            version: 0,
        })
    }

    /// A search that answers at once with what it knows, then hands on what
    /// it finds later until its task is over.
    pub(super) fn staged(
        search: impl Fn(&str, Found, &mut Window, &mut App) -> (Vec<SearchableItem>, Option<Task<()>>)
        + 'static,
        version: u64,
    ) -> Self {
        Self(Source::Staged {
            search: Rc::new(search),
            version,
        })
    }

    /// What it finds for `query`.
    pub(super) fn find(
        &self,
        query: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<Vec<SearchableItem>> {
        match &self.0 {
            Source::Fixed(items) => Task::ready(matching(items, query)),
            Source::Search { search, .. } => search(query, window, cx),
            Source::Staged { search, .. } => {
                Task::ready(search(query, Rc::new(|_, _, _| {}), window, cx).0)
            }
        }
    }

    /// Whether `other` is a copy of this one.
    pub(super) fn is_same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Source::Fixed(a), Source::Fixed(b)) => Rc::ptr_eq(a, b),
            (Source::Search { search: a, .. }, Source::Search { search: b, .. }) => {
                Rc::ptr_eq(a, b)
            }
            _ => false,
        }
    }

    /// Tells one [`search`](Self::search) from another: when `version`
    /// changes while the component is open, it runs the shown text again.
    /// A fixed list needs none.
    #[must_use]
    pub fn version(mut self, version: u64) -> Self {
        if let Source::Search {
            version: current, ..
        } = &mut self.0
        {
            *current = version;
        }
        self
    }
}

impl<I: IntoIterator<Item = SearchableItem>> From<I> for SearchSource {
    fn from(items: I) -> Self {
        Self::new(items)
    }
}

/// The answer of a search that is already there, which shows without a frame
/// of waiting.
pub(super) fn ready(search: &mut Task<Vec<SearchableItem>>) -> Option<Vec<SearchableItem>> {
    match Pin::new(search).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(items) => Some(items),
        Poll::Pending => None,
    }
}

/// The `items` a fixed list finds for `query`.
pub(super) fn matching(items: &[SearchableItem], query: &str) -> Vec<SearchableItem> {
    let query = query.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            contains(&item.label, &query) || item.keywords.iter().any(|word| contains(word, &query))
        })
        .cloned()
        .collect()
}

/// The `items` already shown whose label holds `query`, shown while a
/// search for it runs.
pub(super) fn narrowed(items: &[SearchableItem], query: &str) -> Vec<SearchableItem> {
    let query = query.trim().to_lowercase();
    items
        .iter()
        .filter(|item| contains(&item.label, &query))
        .cloned()
        .collect()
}

fn contains(text: &str, query_lower: &str) -> bool {
    text.to_lowercase().contains(query_lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: &[SearchableItem]) -> Vec<&str> {
        items.iter().map(|item| item.id.as_ref()).collect()
    }

    #[test]
    fn a_fixed_list_matches_labels_and_keywords() {
        let items = [
            SearchableItem::new("home", "Go Home"),
            SearchableItem::new("settings", "Settings").keywords(["Preferences"]),
        ];
        assert_eq!(ids(&matching(&items, "")), ["home", "settings"]);
        assert_eq!(ids(&matching(&items, " HOME ")), ["home"]);
        assert_eq!(ids(&matching(&items, "pref")), ["settings"]);
        assert!(matching(&items, "zzz").is_empty());
        assert!(narrowed(&items, "pref").is_empty());
        assert_eq!(ids(&narrowed(&items, "set")), ["settings"]);
    }

    #[test]
    fn a_version_belongs_to_a_search() {
        let version = |source: SearchSource| source.0.version();
        let search = SearchSource::search(|_, _, _| Task::ready(Vec::new()));
        assert_eq!(version(search.version(3)), Some(3));
        assert_eq!(version(SearchSource::new([]).version(3)), None);
    }
}
