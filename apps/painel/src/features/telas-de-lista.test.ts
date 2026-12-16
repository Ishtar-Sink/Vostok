import { describe, expect, it } from 'vitest';
import boardCss from './board/board.module.css?raw';
import boardRaw from './board/board.tsx?raw';
import documentsCss from './documents/documents-page.module.css?raw';
import documentsPage from './documents/documents-page.tsx?raw';
import blockInput from './settings/fields/block-input.tsx?raw';
import colorInput from './settings/fields/color-input.tsx?raw';
import compositeInput from './settings/fields/composite-input.tsx?raw';
import fieldsCss from './settings/fields/fields.module.css?raw';
import pathInput from './settings/fields/path-input.tsx?raw';
import selectInput from './settings/fields/select-input.tsx?raw';
import textInput from './settings/fields/text-input.tsx?raw';
import settingFieldCss from './settings/setting-field.module.css?raw';
import settingField from './settings/setting-field.tsx?raw';
import settingsCategoryCss from './settings/settings-category.module.css?raw';
import searchMark from './settings/search-mark.tsx?raw';
import settingsCategory from './settings/settings-category.tsx?raw';
import settingsResults from './settings/settings-results.tsx?raw';
import settingsSaveBar from './settings/settings-savebar.tsx?raw';
import settingsSearchField from './settings/settings-search-field.tsx?raw';
import settingsLayout from './settings/settings-layout.tsx?raw';
import settingsNavCss from './settings/settings-nav.module.css?raw';
import settingsNav from './settings/settings-nav.tsx?raw';
import settingsCss from './settings/settings-page.module.css?raw';
import settingsPage from './settings/settings-page.tsx?raw';
import workCss from './work/work-frame.module.css?raw';
import workFrame from './work/work-frame.tsx?raw';
import workControls from './work/work-controls.tsx?raw';
import workIcons from './work/work-icons.tsx?raw';
import workPage from './work/work-page.tsx?raw';
import workViewsCss from './work/work-views.module.css?raw';
import workViews from './work/work-views.tsx?raw';

const RAW_CONTROL = /<(select|textarea|button|input|fieldset)[\s>]/;
const RAW_CONTROL_WITHOUT_FIELDSET = /<(select|textarea|button|input)[\s>]/;

const screens = {
  'documents-page': documentsPage,
  board: boardRaw,
  'settings-page': settingsPage,
  'settings-layout': settingsLayout,
  'settings-nav': settingsNav,
  'settings-category': settingsCategory,
  'settings-search-field': settingsSearchField,
  'settings-results': settingsResults,
  'settings-savebar': settingsSaveBar,
  'search-mark': searchMark,
  'work-frame': workFrame,
  'work-page': workPage,
  'work-controls': workControls,
  'work-views': workViews,
  'work-icons': workIcons,
  'setting-field': settingField,
  'text-input': textInput,
  'select-input': selectInput,
  'block-input': blockInput,
  'path-input': pathInput,
};

describe('telas de lista e de configurações', () => {
  it.each(Object.entries(screens))('as telas de lista e de configurações não têm campo, seleção nem botão cru: %s', (_name, text) => {
    expect(text).not.toMatch(RAW_CONTROL);
  });

  it('o composite-input não tem campo, seleção nem botão cru, fora os fieldset dos grupos', () => {
    expect(compositeInput).not.toMatch(RAW_CONTROL_WITHOUT_FIELDSET);
  });

  it('o seletor de cor é o único campo cru das configurações', () => {
    expect(colorInput.match(/<input/g)).toHaveLength(1);
    expect(colorInput).toContain('type="color"');
  });

  it.each([
    ['board', boardCss],
    ['settings-page', settingsCss],
    ['fields', fieldsCss],
    ['settings-nav', settingsNavCss],
    ['settings-category', settingsCategoryCss],
    ['setting-field', settingFieldCss],
    ['documents-page', documentsCss],
    ['work-frame', workCss],
    ['work-views', workViewsCss],
  ])('o CSS das telas não repete botão, seleção nem campo: %s', (_name, css) => {
    expect(css).not.toMatch(/\.filters|appearance|\.selectWrap|\.chevron|\.orderToggle|\.sectionToggle|\.groupList button|\.control\b|\.notice|\.saved|\.alert|\.warning/);
  });

  it.each(['work-page', 'documents-page', 'settings-page'])('cada tela abre com o PageHeader: %s', (name) => {
    expect(screens[name as keyof typeof screens]).toMatch(/<PageHeader/);
  });
});
