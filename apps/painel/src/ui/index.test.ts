import { describe, expect, it } from 'vitest';
import * as ui from './index';
import indexText from './index.ts?raw';

const NOMES = [
  'AppShell',
  'AttachmentList',
  'Autocomplete',
  'Badge',
  'BottomSheet',
  'Breadcrumbs',
  'Button',
  'Callout',
  'Card',
  'CardLink',
  'CheckList',
  'Checkbox',
  'CodeBlock',
  'CodeCompare',
  'ConfirmDialog',
  'ConfirmPopover',
  'ConnectionStatus',
  'CopyButton',
  'DataTable',
  'Dialog',
  'Disclosure',
  'EmptyState',
  'ErrorState',
  'FileDrop',
  'IconButton',
  'ImageViewer',
  'Kbd',
  'LoadingState',
  'MenuButton',
  'MultiSelect',
  'NumberField',
  'PageHeader',
  'PaneTabs',
  'Popover',
  'ProgressBar',
  'Prose',
  'ReviewChecklist',
  'SegmentedField',
  'SegmentedProgress',
  'SelectField',
  'ShortcutLegend',
  'SplitDialog',
  'StepList',
  'Switch',
  'Tabs',
  'TagField',
  'TextAreaField',
  'TextField',
  'Timeline',
  'Toast',
  'ToastRegion',
  'Toolbar',
  'Tooltip',
  'TreeView',
  'VideoPlayer',
  'ViewSwitcher',
  'HomeIcon',
  'LayersIcon',
];

describe('índice de ui', () => {
  it('exporta cada componente do painel', () => {
    for (const nome of NOMES) expect(ui).toHaveProperty(nome);
  });

  it('o índice tem uma linha por componente e uma para os ícones', () => {
    expect(indexText.match(/^export \* from /gm)?.length).toBe(56);
  });
});
