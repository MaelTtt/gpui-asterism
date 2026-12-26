// Bundled by run.mjs. Renders one component's parity cases under one Astryx
// theme and mode, and exposes the paint extraction to the driver.
import * as Core from '@astryxdesign/core';
import {dockerfile} from '@astryxdesign/core/CodeBlock/languages/dockerfile';
import {graphql} from '@astryxdesign/core/CodeBlock/languages/graphql';
import {java} from '@astryxdesign/core/CodeBlock/languages/java';
import {lua} from '@astryxdesign/core/CodeBlock/languages/lua';
import {objectiveC} from '@astryxdesign/core/CodeBlock/languages/objective-c';
import {powershell} from '@astryxdesign/core/CodeBlock/languages/powershell';
import {ruby} from '@astryxdesign/core/CodeBlock/languages/ruby';
import {thrift} from '@astryxdesign/core/CodeBlock/languages/thrift';
import {toml} from '@astryxdesign/core/CodeBlock/languages/toml';
import * as CoreTheme from '@astryxdesign/core/theme';
import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
// Every theme package in package.json, by name (run.mjs generates it).
import themeModules from 'parity:themes';
import {createElement as h} from 'react';
import {flushSync} from 'react-dom';
import {createRoot} from 'react-dom/client';

import {caseOrigin, extractCase} from './extract.js';

// `astryx` is core's defaults: no theme object, as in the Rust token export.
const THEMES = {astryx: undefined};
for (const [name, module] of Object.entries(themeModules)) {
  THEMES[name] = module[`${name}Theme`];
  if (!THEMES[name]) throw new Error(`@astryxdesign/theme-${name} does not export ${name}Theme`);
}

const root = createRoot(document.getElementById('root'));

// CodeBlock colors tokens with the CSS Custom Highlight API, which computed
// styles do not show the extractor. Without the API it draws each token as a
// span in the same color.
delete CSS.highlights;

// The cases of the components in PINNED_CLOCK read the time from Date.now()
// and new Date(), pinned for them to this instant so each shows the same on
// every run (`PARITY_NOW` in crates/parity/src/cases.rs places their times on
// the GPUI side).
const PARITY_NOW = Date.UTC(2026, 0, 1);
const RealDate = Date;
class ParityDate extends RealDate {
  constructor(...args) {
    super(...(args.length === 0 ? [PARITY_NOW] : args));
  }
  static now() {
    return PARITY_NOW;
  }
}
const PINNED_CLOCK = new Set([
  'Calendar',
  'DateInput',
  'DateRangeInput',
  'DateTimeInput',
  'PowerSearch',
  'Timer',
  'Timestamp',
]);

// While timers are held, one started with a delay waits for the release to
// run: GPUI's clock stands still while it draws a case, but a slow machine
// can take longer over a hovered control than its tooltip's 200ms.
const startTimer = window.setTimeout.bind(window);
const stopTimer = window.clearTimeout.bind(window);
const heldTimers = new Map();
let hold = null;
window.setTimeout = (run, delay = 0, ...args) => {
  const startedIn = delay > 0 ? hold : null;
  const id = startTimer(() => {
    if (startedIn && startedIn === hold) heldTimers.set(id, () => run(...args));
    else run(...args);
  }, delay);
  return id;
};
window.clearTimeout = id => {
  heldTimers.delete(id);
  stopTimer(id);
};
window.__parityHoldTimers = () => {
  hold = {};
};
window.__parityReleaseTimers = () => {
  hold = null;
  for (const [id, run] of heldTimers) {
    heldTimers.delete(id);
    run();
  }
};

// MediaTheme is exported from core's theme entry point.
function coreComponent(component) {
  const Component = Core[component] ?? CoreTheme[component];
  if (typeof Component !== 'function' && typeof Component !== 'object') {
    throw new Error(`@astryxdesign/core does not export ${component}`);
  }
  return Component;
}

// A case's children: text, a {component, props, children} object, or a list.
function children(value) {
  if (value == null || typeof value === 'string') return value;
  if (Array.isArray(value)) return value.map((v, i) => child(v, i));
  return child(value);
}

function child(value, key) {
  if (typeof value === 'string') return value;
  const read = SEARCHES.has(value.component)
    ? searchProps
    : value.component === 'TopNavMenu'
      ? topNavMenuProps
      : value.component === 'OverflowList'
        ? overflowListProps
        : props;
  return h(
    coreComponent(value.component),
    {...read(value.props), key},
    children(value.children),
  );
}

const SEARCHES = new Set(['CommandPalette', 'Tokenizer', 'Typeahead']);

const isElement = value =>
  value != null &&
  typeof value === 'object' &&
  typeof value.component === 'string' &&
  Object.keys(value).every(k => k === 'component' || k === 'props' || k === 'children');

// A prop that holds an element (a Popover's `content`) is written as
// children are: a {component, props, children} object or a list of them.
// A handler prop written `true` gets a no-op handler, for the parts a
// handler's presence shows (a DialogHeader's close button).
function props(value) {
  if (value == null) return {};
  return Object.fromEntries(
    Object.entries(value).map(([name, v]) => [
      name,
      /^on[A-Z]/.test(name) && v === true
        ? () => {}
        : isElement(v) || (Array.isArray(v) && v.length > 0 && v.every(isElement))
          ? children(v)
          : v,
    ]),
  );
}

function TableWithPlugins({rawProps, rawChildren}) {
  const {plugins: spec, data: rawData = [], idKey: rawIdKey = 'id', ...rest} = rawProps;
  const plugins = [];
  // `groupBy` names the field a row's group is read from.
  const grouped = Core.useTableGroupedRows({
    data: rawData,
    groupBy: r => String(r[spec.groupedRows?.groupBy ?? rawIdKey]),
    collapsedGroups: new Set(spec.groupedRows?.collapsedGroups ?? []),
    onToggleGroup: () => {},
    getRowKey: r => String(r[rawIdKey]),
    groupOrder: spec.groupedRows?.groupOrder,
  });
  const tree = Core.useTableTreeState({
    data: rawData,
    idKey: rawIdKey,
    childrenKey: spec.tree?.childrenKey,
    expandedIds: new Set(spec.tree?.expandedIds ?? []),
    onExpandedIdsChange: () => {},
    indent: spec.tree?.indent,
    treeColumnKey: spec.tree?.treeColumnKey,
  });
  const treePlugin = Core.useTableTreeData({
    ...tree.treeConfig,
    hasExpandAllControl: spec.tree?.hasExpandAllControl,
    hasRowClickExpansion: spec.tree?.hasRowClickExpansion,
  });
  const data = spec.groupedRows ? grouped.data : spec.tree ? tree.visibleData : rawData;
  const idKey = spec.groupedRows ? grouped.idKey : rawIdKey;
  const columnSettings = Core.useTableColumnSettings({
    columns: [],
    activeColumnKeys: spec.columnSettings?.activeColumnKeys ?? [],
    onChangeActiveColumnKeys: () => {},
  });
  if (spec.columnSettings) plugins.push(columnSettings);
  if (spec.columnResize) {
    plugins.push(
      Core.useTableColumnResize({
        columnWidths: spec.columnResize.columnWidths,
        onColumnResizeEnd: () => {},
        minWidth: spec.columnResize.minWidth,
        maxWidth: spec.columnResize.maxWidth,
        columns: rest.columns,
      }),
    );
  }
  if (spec.sortable) {
    plugins.push(
      Core.useTableSortable({
        sort: spec.sortable.sort ?? [],
        onSortChange: () => {},
        isMultiSortEnabled: spec.sortable.multiSort ?? false,
      }),
    );
  }
  // `fields` maps each PowerSearch field a column's `filter` names to the
  // value type of its one operator, which picks the control.
  if (spec.filtering) {
    const {filters = {}, variant, fields = {}} = spec.filtering;
    plugins.push(
      Core.useTableFiltering({
        filters,
        onFilterChange: () => {},
        variant,
        searchConfig: {
          name: 'parity',
          fields: Object.entries(fields).map(([key, value]) => ({
            key,
            label: key,
            operators: [{key: 'is', label: 'is', value}],
          })),
        },
      }),
    );
  }
  if (spec.selection) {
    const {selectionConfig} = Core.useTableSelectionState({
      data,
      idKey: rawIdKey,
      selectedKeys: new Set(spec.selection.selectedKeys ?? []),
      setSelectedKeys: () => {},
    });
    plugins.push(Core.useTableSelection(selectionConfig));
  }
  if (spec.rowExpansion) {
    const detailKey = spec.rowExpansion.detailKey ?? 'detail';
    plugins.push(
      Core.useTableRowExpansion({
        expandedKeys: new Set(spec.rowExpansion.expandedKeys ?? []),
        onToggle: () => {},
        getRowKey: r => String(r[rawIdKey]),
        renderExpanded: r => r[detailKey],
      }),
    );
  }
  if (spec.rowStatus) {
    const statusKey = spec.rowStatus.statusKey ?? 'status';
    plugins.push(
      Core.useTableRowStatus({
        getStatus: r => {
          const v = r[statusKey];
          if (v == null) return null;
          if (v === 'success' || v === 'warning' || v === 'error') {
            return {status: v, label: v};
          }
          if (v === 'info') {
            return {color: 'blue', icon: 'info', label: 'info'};
          }
          if (v === 'accent') {
            return {color: 'accent', label: 'accent'};
          }
          if (v === 'neutral') {
            return {color: 'gray', label: 'neutral'};
          }
          return null;
        },
      }),
    );
  }
  if (spec.groupedRows) plugins.push(grouped.plugin);
  if (spec.tree) plugins.push(treePlugin);
  if (spec.stickyColumns) {
    plugins.push(
      Core.useTableStickyColumns({
        startKeys: spec.stickyColumns.startKeys,
        endKeys: spec.stickyColumns.endKeys,
      }),
    );
  }
  if (spec.infiniteScroll) {
    plugins.push(
      Core.useTableInfiniteScroll({
        hasMore: spec.infiniteScroll.hasMore ?? false,
        isLoading: spec.infiniteScroll.isLoading ?? false,
        // Not a Promise: the sentinel's automatic request pauses at once,
        // so a capture shows the command at rest.
        onLoadMore: () => undefined,
      }),
    );
  }
  if (spec.pagination) {
    plugins.push(
      Core.useTablePagination({
        ...spec.pagination,
        onPageChange: () => {},
        onPageSizeChange: () => {},
      }),
    );
  }
  const table = h(Core.Table, {...props(rest), data, idKey, plugins}, children(rawChildren));
  // Pagination renders beside the table as siblings in a fragment; a page
  // puts them in a block, not the case frame's row.
  return spec.pagination ? h('div', {style: {width: '100%'}}, table) : table;
}

// Astryx's option data has no layout or end content: a caller shows them
// with `renderOption` and a `SelectorOption`, as a case does by setting
// `layout` or `endContent` on an option.
function selectorProps({renderOption, renderValue, ...raw}) {
  const flat = (raw.options ?? []).flatMap(o => (o?.type === 'section' ? o.options : [o]));
  const custom = flat.some(o => o && typeof o === 'object' && ('layout' in o || 'endContent' in o));
  const base = {
    ...props(raw),
    ...(renderOption == null ? {} : {renderOption: optionTemplate(renderOption)}),
    ...(renderValue == null ? {} : {renderValue: optionTemplate(renderValue)}),
  };
  if (!custom || renderOption != null) return base;
  return {
    ...base,
    renderOption: option =>
      h(Core.SelectorOption, {
        icon: option.icon,
        label: option.label ?? option.value,
        description: option.description,
        layout: option.layout,
        endContent: option.endContent && children(option.endContent),
      }),
  };
}

// A MultiSelector shows its options' labels alone, and the rest of an option
// through `renderOption`, as a case does by giving any option an icon, a
// description or end content. `formatValue` is a template whose `{count}`
// takes the count, and `renderTrigger` the element the props are spread on.
function multiSelectorProps({formatValue, renderTrigger, ...raw}) {
  const flat = raw.options.flatMap(o => (o?.type === 'section' ? o.options : [o]));
  const rich = flat.some(o => o?.icon || o?.description || o?.endContent);
  return {
    ...selectorProps(raw),
    onChange: () => {},
    ...(renderTrigger == null
      ? {}
      : {
          renderTrigger: given =>
            h(
              coreComponent(renderTrigger.component),
              {...props(renderTrigger.props), ...given},
              children(renderTrigger.children),
            ),
        }),
    ...(rich && raw.renderOption == null
      ? {
          renderOption: option =>
            h(Core.SelectorOption, {
              icon: option.icon,
              label: option.label,
              description: option.description,
              layout: option.layout,
              endContent: option.endContent && children(option.endContent),
            }),
        }
      : {}),
    ...(formatValue == null
      ? {}
      : {formatValue: items => formatValue.replace('{count}', String(items.length))}),
  };
}

// A List's `reorderable` is written `{"fixedKeys": [...]}`: the object
// `createReorderable` makes, which reports nothing, and keeps the rows with
// those keys in place. One object per spec, so a render keeps the session.
const reorderables = new Map();
function listProps(raw) {
  const {reorderable, ...rest} = raw;
  if (reorderable == null) return props(raw);
  const spec = JSON.stringify(reorderable);
  if (!reorderables.has(spec)) {
    const fixed = reorderable.fixedKeys ?? [];
    reorderables.set(
      spec,
      Core.createReorderable({onReorder: () => {}, isReorderable: key => !fixed.includes(key)}),
    );
  }
  return {...props(rest), reorderable: reorderables.get(spec)};
}

// `reorderable` as a List's, and `renderOption` as the element it returns,
// whose `{label}` takes the option's label.
function transferListProps({renderOption, ...raw}) {
  return {
    ...listProps(raw),
    onChange: () => {},
    ...(renderOption == null ? {} : {renderOption: optionTemplate(renderOption)}),
  };
}

// An option's renderer from the element it returns, whose `{label}` takes
// the option's label.
function optionTemplate(element) {
  const template = JSON.stringify(element);
  return option =>
    children(JSON.parse(template.replaceAll('{label}', option.label ?? option.value)));
}

// A ComplexSelector opens only when asked: `handleRef: "open"` asks through
// its handle once it has mounted.
function complexSelectorProps({handleRef, ...raw}) {
  return {
    ...props(raw),
    ...(handleRef === 'open' ? {handleRef: openOnMount} : {}),
  };
}
const openOnMount = handle => handle && queueMicrotask(() => handle.open());

// A Carousel scrolls to an item once it has mounted:
// `handleRef: {scrollTo: index}` asks through its handle. Once: it hands over
// a new one as its edges change, and asking that again mid-scroll goes past.
function carouselProps({handleRef, ...raw}) {
  if (handleRef == null) return props(raw);
  let asked = false;
  const scrollOnMount = handle => {
    if (!handle || asked) return;
    asked = true;
    queueMicrotask(() => handle.scrollTo(handleRef.scrollTo));
  };
  return {...props(raw), handleRef: scrollOnMount};
}

// A TransferListSelector has no handle: `ref: "open"` presses its trigger.
function transferListSelectorProps({ref, ...raw}) {
  return {...transferListProps(raw), ...(ref === 'open' ? {ref: pressOnMount} : {})};
}
// Once each: React hands a ref over again as the popup opens.
const pressed = new WeakSet();
const pressOnMount = trigger => {
  if (!trigger || pressed.has(trigger)) return;
  pressed.add(trigger);
  queueMicrotask(() => trigger.click());
};

// A ResizeHandle needs a live region: `resizable` is written as
// useResizable's options, and the case lays the region's pane, its handle
// and the rest out in a frame (`ResizeHandleCase` in
// crates/parity/src/cases.rs). An overlay handle sits inside its pane.
function ResizeHandleCase({rawProps}) {
  const {resizable: spec = {}, ...rest} = rawProps;
  const horizontal = rest.direction !== 'vertical';
  const region = Core.useResizable({...spec, direction: horizontal ? 'horizontal' : 'vertical'});
  const overlay = rest.position === 'overlay';
  const handle = h(Core.ResizeHandle, {...props(rest), resizable: region, key: 'handle'});
  const pane = h(
    'div',
    {
      key: 'pane',
      style: {
        position: 'relative',
        flex: 'none',
        ...(horizontal ? {width: region.size, height: '100%'} : {height: region.size, width: '100%'}),
      },
    },
    overlay ? handle : null,
  );
  const fill = h('div', {key: 'rest', style: {flex: '1 1 0%', minWidth: 0, minHeight: 0}});
  const beside = overlay ? [] : [handle];
  const parts = rest.isReversed ? [fill, ...beside, pane] : [pane, ...beside, fill];
  return h(
    'div',
    {style: {display: 'flex', flexDirection: horizontal ? 'row' : 'column', width: 240, height: 120}},
    parts,
  );
}
// A TableSelectionToolbar case writes the selection as its count, and a
// `renderSelectionLabel` as a template whose `{count}` takes the count.
function selectionToolbarProps({selection, renderSelectionLabel, ...rest}) {
  const count = selection?.selectedCount ?? 0;
  return {
    ...props(rest),
    selection: {
      selectedKeys: new Set(Array.from({length: count}, (_, i) => String(i))),
      selectedCount: count,
      hasSelection: count > 0,
      clearSelection: () => {},
    },
    ...(renderSelectionLabel == null
      ? {}
      : {renderSelectionLabel: n => renderSelectionLabel.replace('{count}', String(n))}),
  };
}

// `overflowRenderer` as the element it returns, whose `{count}` takes the
// number of folded items.
function overflowListProps({overflowRenderer, ...rest}) {
  if (overflowRenderer == null) return props(rest);
  const template = JSON.stringify(overflowRenderer);
  return {
    ...props(rest),
    overflowRenderer: items =>
      children(JSON.parse(template.replaceAll('{count}', String(items.length)))),
  };
}

// A Citation's `source.icon` holds an element one level down.
function citationProps(raw) {
  const {source, ...rest} = raw;
  if (source == null || !isElement(source.icon)) return props(raw);
  return {...props(rest), source: {...source, icon: children(source.icon)}};
}

// A TreeList's items hold their content elements at every depth.
function treeListProps({items, ...rest}) {
  const item = ({children: nested, ...own}) => ({
    ...props(own),
    ...(nested == null ? {} : {children: nested.map(item)}),
  });
  return {...props(rest), items: items.map(item)};
}

// A TopNavMenu's items hold their icon elements.
function topNavMenuProps({items, ...rest}) {
  return {...props(rest), items: items.map(props)};
}

// The `searchSource` of a component that searches is written as the items it
// finds (`group` names an item's heading), or as one that never answers, and
// `renderItem` and `renderToken` as what they draw for each item, by id.
function searchProps({searchSource, renderItem, renderToken, ...rest}) {
  const never = () => new Promise(() => {});
  const items = searchSource.items.map(({group, ...item}) => ({
    ...item,
    ...(group == null ? {} : {auxiliaryData: {group}}),
  }));
  return {
    ...props(rest),
    searchSource: searchSource.isPending
      ? {bootstrap: never, search: never}
      : Core.createStaticSource(items, {keywords: item => item.keywords ?? []}),
    ...(renderItem == null
      ? {}
      : {renderItem: item => children(renderItem[item.id]) ?? item.label}),
    ...(renderToken == null ? {} : {renderToken: item => children(renderToken[item.id])}),
  };
}

// A PowerSearch's `config` holds the icons of its fields as elements, and the
// `searchSource` of an operator's value as searchProps reads one.
function powerSearchProps({config, ...rest}) {
  const operator = ({value, ...own}) => ({
    ...own,
    value: value.searchSource == null ? value : searchProps(value),
  });
  const field = ({operators, ...own}) => ({
    ...props(own),
    operators: operators.map(operator),
  });
  return {
    ...props(rest),
    config: {...config, fields: config.fields.map(field)},
    onChange: () => {},
  };
}

// A trigger of a ChatComposerInput writes as `deserialize` the tokens it
// knows. Choosing an item inserts the one whose value is the trigger's
// character and the item's id, or that text.
function triggerProps({deserialize = [], ...rest}) {
  const tokens = deserialize.map(props);
  const token = value => tokens.find(token => token.value === value);
  return {
    ...searchProps(rest),
    deserialize: word => token(word) ?? null,
    onSelect: item => {
      const value = `${rest.character}${item.id}`;
      return token(value) ?? `${value} `;
    },
  };
}

// A date component's `dateConstraints` are written by the names of the rules
// here.
const DATE_CONSTRAINTS = {weekdays: date => date.getDay() % 6 !== 0};
// A DateRangeInput's `presets` hold the `range` their `getRange` returns.
function dateProps({dateConstraints, presets, ...rest}) {
  return {
    ...props(rest),
    ...(dateConstraints == null
      ? {}
      : {dateConstraints: dateConstraints.map(name => DATE_CONSTRAINTS[name])}),
    ...(presets == null
      ? {}
      : {presets: presets.map(({label, range}) => ({label, getRange: () => range}))}),
  };
}

// A FileInput's `value` is written as its file's name, or a list of them.
function fileProps({value, ...rest}) {
  const file = name => new File([], name);
  return {
    ...props(rest),
    value: Array.isArray(value) ? value.map(file) : value == null ? null : file(value),
    onChange: () => {},
  };
}

// The languages Astryx ships as modules, which a CodeBlock's `language` is
// written by the name of.
const LANGUAGES = [dockerfile, graphql, java, lua, objectiveC, powershell, ruby, thrift, toml];
function codeBlockProps({language, ...rest}) {
  const module = LANGUAGES.find(({identifiers}) => identifiers.includes(language));
  return {...props(rest), ...(language == null ? {} : {language: module ?? language})};
}

const DATE_COMPONENTS = new Set(['Calendar', 'DateInput', 'DateRangeInput']);

function caseProps(component, raw) {
  // It calls the `onChange` it requires as keys enter a date or time.
  if (component === 'DateTimeInput') return {...dateProps(raw), onChange: () => {}};
  // And a segment pressed in its middle, as one is right to left.
  if (component === 'SegmentedControl') return {...props(raw), onChange: () => {}};
  if (DATE_COMPONENTS.has(component)) return dateProps(raw);
  if (SEARCHES.has(component)) return searchProps(raw);
  if (component === 'ChatComposerInput') {
    return {...raw, triggers: raw.triggers?.map(triggerProps)};
  }
  if (component === 'CodeBlock') return codeBlockProps(raw);
  if (component === 'PowerSearch') return powerSearchProps(raw);
  if (component === 'FileInput') return fileProps(raw);
  if (component === 'Citation') return citationProps(raw);
  if (component === 'Selector') return selectorProps(raw);
  if (component === 'MultiSelector') return multiSelectorProps(raw);
  if (component === 'ComplexSelector') return complexSelectorProps(raw);
  if (component === 'TableSelectionToolbar') return selectionToolbarProps(raw);
  if (component === 'OverflowList') return overflowListProps(raw);
  if (component === 'List') return listProps(raw);
  if (component === 'Carousel') return carouselProps(raw);
  if (component === 'TransferList') return transferListProps(raw);
  if (component === 'TransferListSelector') return transferListSelectorProps(raw);
  if (component === 'TreeList') return treeListProps(raw);
  if (component === 'TopNavMenu') return topNavMenuProps(raw);
  if (component === 'ChatTokenizedText') return {...raw, tokens: raw.tokens?.map(props)};
  return props(raw);
}

const CHAT_BLOCKS = new Set([
  'ChatComposer',
  'ChatComposerInput',
  'ChatLayoutScrollButton',
  'ChatMessage',
  'ChatMessageBubble',
  'ChatMessageMetadata',
  'ChatSystemMessage',
  'ChatToolCalls',
]);

function caseElement(component, c, i) {
  const Component = coreComponent(component);
  const el =
    component === 'Table' && c.props?.plugins && !Array.isArray(c.props.plugins)
      ? h(TableWithPlugins, {rawProps: c.props, rawChildren: c.children})
      : component === 'ResizeHandle'
        ? h(ResizeHandleCase, {rawProps: c.props ?? {}})
        : h(
            Component,
            caseProps(component, c.props ?? {}),
            component === 'ComplexSelector' ? () => children(c.children) : children(c.children),
          );
  // The slot's height is rounded up to a whole pixel once laid out, so every
  // case starts on whole pixels: Chrome snaps paint to the device pixel grid
  // by page position, and GPUI's capture does the same.
  // A CollapsibleGroup without dividers renders its items as siblings in a
  // fragment, as a ChatMessageBubble does its name and metadata; a page puts
  // them in a block, not the case frame's row. The parts of a conversation
  // span the column they are in, and so do a PowerSearch and a TransferList,
  // which have no width of their own.
  const placed =
    (component === 'CollapsibleGroup' && !c.props?.hasDividers) ||
    component === 'PowerSearch' ||
    component === 'TransferList' ||
    CHAT_BLOCKS.has(component)
      ? h('div', {style: {width: '100%'}}, el)
      : component === 'ChatComposerDrawer'
        ? // Room for the edge it tucks under the composer, or that would lie
          // over the next case.
          h('div', {style: {width: '100%', paddingBottom: 'var(--radius-chat)'}}, el)
        : el;
  // As an app laid out right to left sets it: the document's direction, and
  // the one Astryx reads. The words stay English.
  const directed = c.rtl
    ? h(Core.InternationalizationProvider, {locale: 'en', dir: 'rtl'}, placed)
    : placed;
  return h(
    'div',
    {key: i, 'data-parity-slot': i},
    h(
      'div',
      {
        'data-parity-case': i,
        dir: c.rtl ? 'rtl' : undefined,
        style: {
          display: 'flex',
          alignItems: 'flex-start',
          width: c.width == null ? 'max-content' : `${c.width}px`,
        },
      },
      directed,
    ),
  );
}

// Every case but the overlay ones, or the overlay case `only` alone: an open
// popover would cover the cases after it, and opening one light-dismisses
// another.
window.__parityRender = async ({component, cases, theme, mode, only}) => {
  if (!(theme in THEMES)) throw new Error(`unknown theme ${theme}`);
  globalThis.Date = PINNED_CLOCK.has(component) ? ParityDate : RealDate;
  const shown = cases
    .map((c, i) => [c, i])
    .filter(([c, i]) => (only == null ? !c.overlay : i === only));
  // Right to left, an overlay case starts as far from the page's right edge
  // as it otherwise does from the left: its layers have the same room.
  const mirrored = only != null && Boolean(cases[only].rtl);
  const [x, y] = (only == null ? null : cases[only].at) ?? [24, 24];
  // An open dialog without an offset goes by the document's direction.
  document.documentElement.dir = mirrored ? 'rtl' : 'ltr';
  // A state of the last page may have scrolled it. A layer anchored to an
  // element (a Carousel's buttons) keeps the scroll it first saw, and is
  // drawn that far off once a shorter page has none.
  scrollTo(0, 0);
  const tree = () =>
    h(
      Core.Theme,
      {theme: THEMES[theme], mode},
      h(
        'div',
        {
          id: 'parity-page',
          style: {
            backgroundColor: 'var(--color-background-body)',
            padding: mirrored ? `${y}px ${x}px 24px 24px` : `${y}px 24px 24px ${x}px`,
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'flex-start',
            gap: '24px',
            minHeight: '100vh',
            boxSizing: 'border-box',
          },
        },
        shown.map(([c, i]) => caseElement(component, c, i)),
      ),
    );
  flushSync(() => root.render(tree()));
  await document.fonts.ready;
  // A component's lazy parts (ProgressBar's mark tooltip) are in the bundle,
  // so they load before the next task. Mounted before that, React shows a
  // fallback and replaces it up to 300ms later, dropping a case's focus.
  await new Promise(r => setTimeout(r));
  // Mounted again now that the theme's fonts are in, and anew for each
  // theme, as GPUI draws each: a component that measures itself as it
  // mounts (a TabList scrolling its selected tab into view) measures the
  // text it shows.
  flushSync(() => root.render(null));
  flushSync(() => root.render(tree()));
  await document.fonts.ready;
  // A component may render again once it has mounted, at another height: a
  // CommandPalette asks its source for the first list in an effect.
  await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
  // A streamed text grows by the frame, so its slot is measured once it is
  // all there.
  if (shown.some(([c]) => c.props?.isStreaming)) {
    const page = document.getElementById('parity-page');
    for (let still = 0, length = -1; still < 5; still++) {
      await new Promise(r => requestAnimationFrame(r));
      if (page.textContent.length !== length) still = 0;
      length = page.textContent.length;
    }
  }
  // A carousel scrolls smoothly to the item its handle was asked for, then
  // its buttons fade in or out.
  if (shown.some(([c]) => c.props?.handleRef?.scrollTo != null)) {
    const rows = [...document.querySelectorAll('.astryx-carousel-scroller')];
    if (!rows.length) throw new Error('no carousel to wait for');
    for (let still = 0, before = ''; still < 30; still++) {
      await new Promise(r => requestAnimationFrame(r));
      const now = rows.map(row => row.scrollLeft).join();
      if (now !== before) still = 0;
      before = now;
    }
  }
  for (const slot of document.querySelectorAll('[data-parity-slot]')) {
    const box = slot.firstElementChild;
    const {width, height} = box.getBoundingClientRect();
    slot.style.height = `${Math.ceil(height)}px`;
    // A case laid out right to left starts at its right edge.
    if (box.dir === 'rtl') box.style.marginLeft = `${Math.ceil(width) - width}px`;
  }
  await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
};

window.__parityOrigin = i =>
  caseOrigin(document.querySelector(`[data-parity-case="${i}"]`));

window.__parityExtract = i =>
  extractCase(document.querySelector(`[data-parity-case="${i}"]`));
