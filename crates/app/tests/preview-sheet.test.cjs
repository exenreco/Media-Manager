const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

test('one utility sidebar activation opens the mobile sheet on the next frame', () => {
  const frames = [];
  let observer;
  const element = () => ({
    addEventListener() {}, removeEventListener() {}, setAttribute() {}, removeAttribute() {},
    contains() { return false; }, classList: { contains() { return false; } },
  });
  const main = Object.assign(element(), {
    dataset: { utilitySidebar: 'false', mediaSelected: 'false', view: 'welcome' },
    children: [], style: { setProperty() {}, removeProperty() {} },
    classList: { contains(name) { return name === 'mobile-app'; } },
    attributes: {},
    setAttribute(name, value) { this.attributes[name] = value; },
    removeAttribute(name) { delete this.attributes[name]; },
    hasAttribute(name) { return name in this.attributes; },
  });
  const close = { focus() {} };
  const panel = Object.assign(element(), {
    parentElement: { children: [] }, style: { removeProperty() {} },
    querySelector(selector) { return selector === '.preview-sheet-close' ? close : element(); },
  });
  const document = Object.assign(element(), {
    querySelector() { return main; }, getElementById() { return panel; }, activeElement: null,
  });
  const window = Object.assign(element(), { visualViewport: null });
  const source = fs.readFileSync(path.join(__dirname, '../src/preview-sheet.js'), 'utf8')
    .split('// Keep the document-eval channel alive')[0];
  vm.runInNewContext(source, {
    window, document, innerHeight: 800, performance: { now: () => 0 },
    matchMedia: () => Object.assign(element(), { matches: false }),
    MutationObserver: class { constructor(callback) { observer = callback; } observe() {} disconnect() {} },
    requestAnimationFrame: callback => (frames.push(callback), frames.length),
    cancelAnimationFrame() {}, clearTimeout() {}, setTimeout() {},
  });

  main.dataset.utilitySidebar = 'true';
  observer();
  assert.equal(main.attributes['data-preview-sheet'], 'entering');
  assert.equal(frames.length, 1);
  frames.shift()();
  assert.equal(main.attributes['data-preview-sheet'], 'open');
  assert.equal(frames.length, 0);
});
