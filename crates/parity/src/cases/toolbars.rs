//! Toolbars.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Axis, ElementId, ElementSize, IntoElement, SectionDivider, SectionVariant,
    Styled as _, TableSelectionToolbar, Toolbar, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children,
    buttons::typed_button,
    layout::typed_overflow_list,
    navigation::typed_tab_list,
    node, parse,
    values::{ElementProps, Step, WidthStyle},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ToolbarProps {
    label: String,
    start_content: Option<ElementProps>,
    center_content: Option<ElementProps>,
    end_content: Option<ElementProps>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    gap: Option<Step>,
    orientation: Option<Astryx<Axis>>,
    variant: Option<Astryx<SectionVariant>>,
    #[serde(default)]
    dividers: Vec<Astryx<SectionDivider>>,
    style: Option<WidthStyle>,
}

#[derive(Clone, Copy)]
enum Lane {
    Start,
    Center,
    End,
}

/// A toolbar whose lanes a case fills.
trait Lanes: Sized {
    fn add(self, lane: Lane, child: impl IntoElement + 'static) -> Self;
}

impl Lanes for Toolbar {
    fn add(self, lane: Lane, child: impl IntoElement + 'static) -> Self {
        match lane {
            Lane::Start => self.start(child),
            Lane::Center => self.center(child),
            Lane::End => self.end(child),
        }
    }
}

impl Lanes for TableSelectionToolbar {
    fn add(self, lane: Lane, child: impl IntoElement + 'static) -> Self {
        match lane {
            Lane::Start => self.start(child),
            Lane::Center => self.center(child),
            Lane::End => unreachable!("the selection toolbar fills its end lane"),
        }
    }
}

/// Adds a slot's elements to a toolbar lane, a Button or a TabList kept
/// typed so the toolbar sees whether to compensate its edge.
fn toolbar_lane<T: Lanes>(
    mut toolbar: T,
    lane: Lane,
    elements: Option<ElementProps>,
    parent: &ElementId,
) -> Result<T, String> {
    let name = match lane {
        Lane::Start => "start",
        Lane::Center => "center",
        Lane::End => "end",
    };
    for (i, element) in elements
        .map(ElementProps::into_vec)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
    {
        let id = ElementId::Name(format!("{parent}-{name}-{i}").into());
        toolbar = if element.component == "Button" && element.children.is_none() {
            toolbar.add(lane, typed_button(&element.props, id)?)
        } else if element.component == "TabList" {
            let mut children = Children {
                value: element.children.as_ref(),
                used: false,
            };
            toolbar.add(lane, typed_tab_list(&element.props, &mut children, id)?)
        } else if element.component == "OverflowList" {
            let mut children = Children {
                value: element.children.as_ref(),
                used: false,
            };
            toolbar.add(
                lane,
                typed_overflow_list(&element.props, &mut children, id)?,
            )
        } else {
            let built = node(
                &element.component,
                &element.props,
                element.children.as_ref(),
                id,
            )?;
            toolbar.add(lane, built)
        };
    }
    Ok(toolbar)
}

pub(super) fn toolbar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToolbarProps = parse(props)?;
    let mut toolbar = Toolbar::new(id.clone(), p.label)
        .size(p.size.0)
        .when_some(p.orientation, |t, orientation| t.orientation(orientation.0))
        .dividers(p.dividers.into_iter().map(|d| d.0))
        .when_some(p.variant, |t, variant| t.variant(variant.0))
        .when_some(p.gap.map(|s| s.0), Toolbar::gap)
        .when_some(p.style, |t, style| t.w(px(style.width)));
    toolbar = toolbar_lane(toolbar, Lane::Start, p.start_content, &id)?;
    toolbar = toolbar_lane(toolbar, Lane::Center, p.center_content, &id)?;
    toolbar = toolbar_lane(toolbar, Lane::End, p.end_content, &id)?;
    Ok(toolbar.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSelection {
    selected_count: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TableSelectionToolbarProps {
    selection: TableSelection,
    label: Option<String>,
    clear_label: Option<String>,
    /// Astryx's `renderSelectionLabel`, written as a template whose
    /// `{count}` takes the count (the web harness does the same).
    render_selection_label: Option<String>,
    start_content: Option<ElementProps>,
    center_content: Option<ElementProps>,
    size: Option<Astryx<ElementSize>>,
    variant: Option<Astryx<SectionVariant>>,
    #[serde(default)]
    dividers: Vec<Astryx<SectionDivider>>,
    style: Option<WidthStyle>,
}

pub(super) fn table_selection_toolbar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TableSelectionToolbarProps = parse(props)?;
    let mut toolbar = TableSelectionToolbar::new(id.clone(), p.selection.selected_count)
        .when_some(p.label, TableSelectionToolbar::label)
        .when_some(p.clear_label, TableSelectionToolbar::clear_label)
        .when_some(p.render_selection_label, |t, template| {
            t.selection_label(move |count| template.replace("{count}", &count.to_string()))
        })
        .when_some(p.size, |t, size| t.size(size.0))
        .when_some(p.variant, |t, variant| t.variant(variant.0))
        .dividers(p.dividers.into_iter().map(|d| d.0))
        .when_some(p.style, |t, style| t.w(px(style.width)));
    toolbar = toolbar_lane(toolbar, Lane::Start, p.start_content, &id)?;
    toolbar = toolbar_lane(toolbar, Lane::Center, p.center_content, &id)?;
    Ok(toolbar.into_any_element())
}
