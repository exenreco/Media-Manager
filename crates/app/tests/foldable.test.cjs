const {test} = require('node:test');
const assert = require('node:assert/strict');
const {foldVisuals} = require('../src/foldable.js');

test('only intermediate angles blur; both closed and fully open screens stay clear', () => {
  const angles = [0, 45, 90, 135, 180];
  const values = angles.map(angle => foldVisuals({available:true, angle}));
  assert.deepEqual(values.map(value => value.blur), [0, 13.5, 9, 4.5, 0]);
  assert.equal(values[0].partial, false);
  assert.equal(values.at(-1).partial, false);
  assert.equal(foldVisuals({available:true, angle:179.9}).blur, 0);
});

test('missing or invalid hardware data never blurs ordinary devices', () => {
  for (const state of [undefined, {}, {available:false,angle:90}, {available:true,angle:NaN}, {available:true,angle:Infinity}, {available:true,angle:'90'}]) {
    assert.equal(foldVisuals(state).blur, 0);
    assert.equal(foldVisuals(state).partial, false);
  }
  assert.equal(foldVisuals({available:true,angle:-20}).blur, 0);
  assert.equal(foldVisuals({available:true,angle:360}).blur, 0);
});

test('native closed/open posture clears a stale angle and partial posture can resume', () => {
  const states = [
    {available:true,angle:90,partial:true},
    {available:true,angle:90,partial:false}, // handoff to the cover screen
    {available:true,angle:90,partial:true},
    {available:true,angle:180,partial:false},
    {available:false,angle:90,partial:true},
  ];
  assert.deepEqual(states.map(state => foldVisuals(state).partial), [true,false,true,false,false]);
});

test('native hinge events coalesce per frame and teardown clears the visual state', () => {
  const vm = require('node:vm');
  const fs = require('node:fs');
  const styles = new Map(), listeners = new Map(), frames = new Map();
  let nextFrame = 0;
  const root = {dataset:{},style:{setProperty:(key,value)=>styles.set(key,value),removeProperty:key=>styles.delete(key)}};
  const requests = [];
  const window = {
    MediaManagerStorage:{postMessage:value=>requests.push(JSON.parse(value))},
    mediaManagerFoldState:{available:true,angle:90},
    addEventListener:(name,callback)=>listeners.set(name,callback),
    removeEventListener:name=>listeners.delete(name),
  };
  vm.runInNewContext(fs.readFileSync(require.resolve('../src/foldable.js'),'utf8'), {
    window, document:{documentElement:root},
    requestAnimationFrame:callback=>(frames.set(++nextFrame,callback),nextFrame),
    cancelAnimationFrame:id=>frames.delete(id),
  });
  assert.equal(styles.get('--fold-blur'), '9px');
  assert.equal(requests[0].op, 'foldState');
  listeners.get('media-manager-fold')({detail:{available:true,angle:45}});
  listeners.get('media-manager-fold')({detail:{available:true,angle:135}});
  assert.equal(frames.size, 1);
  [...frames.values()][0]();
  assert.equal(styles.get('--fold-blur'), '4.5px');
  listeners.get('media-manager-fold')({detail:{available:true,angle:135,partial:false}});
  [...frames.values()].at(-1)();
  assert.equal(root.dataset.foldPartial, 'false');
  assert.equal(styles.get('--fold-blur'), '0px');
  listeners.get('media-manager-fold')({detail:{available:true,angle:90,partial:true}});
  [...frames.values()].at(-1)();
  assert.equal(root.dataset.foldPartial, 'true');
  assert.equal(styles.get('--fold-blur'), '9px');
  window.mediaManagerFoldCleanup();
  assert.equal(listeners.size, 0);
  assert.equal(styles.has('--fold-blur'), false);
  assert.equal(root.dataset.foldPartial, undefined);
});
