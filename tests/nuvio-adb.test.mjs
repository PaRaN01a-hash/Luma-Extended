import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import helper from '../tools/nuvio-adb.cjs';
test('ADB requires private LAN host and a valid port', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'luna-adb-'));
  const write = (name, value) => fs.writeFileSync(path.join(dir, name), value);
  try {
    write('host', '192.168.1.50\n');
    assert.deepEqual(helper.endpoint(dir), {host:'192.168.1.50', port:5555});
    write('port', '5556');
    assert.equal(helper.endpoint(dir).port, 5556);
    for (const host of ['8.8.8.8','localhost','192.168.1.50;bad','172.32.1.1','']) {
      write('host',host); assert.throws(()=>helper.endpoint(dir));
    }
    write('host','172.16.0.1');
    for (const port of ['0','65536','-1','abc','']) {
      write('port',port); assert.throws(()=>helper.endpoint(dir));
    }
  } finally { fs.rmSync(dir,{recursive:true,force:true}); }
});

test('configured address overrides legacy host and port without altering key folder', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'luma-adb-override-'));
  try {
    // No host file is required for a user-selected address.
    assert.deepEqual(helper.endpoint(dir, '192.168.1.45', '5556'), {host:'192.168.1.45', port:5556});
    assert.deepEqual(helper.endpoint(dir, '10.2.3.4'), {host:'10.2.3.4', port:5555});
    fs.writeFileSync(path.join(dir,'host'), '192.168.1.50');
    fs.writeFileSync(path.join(dir,'port'), '5557');
    assert.deepEqual(helper.endpoint(dir, '192.168.1.45', '5556'), {host:'192.168.1.45', port:5556});
    assert.deepEqual(helper.endpoint(dir), {host:'192.168.1.50', port:5557});
    assert.throws(()=>helper.endpoint(dir, '8.8.8.8', '5555'));
    assert.throws(()=>helper.endpoint(dir, '192.168.1.45', '0'));
    assert.equal(fs.readFileSync(path.join(dir,'host'),'utf8'), '192.168.1.50');
  } finally { fs.rmSync(dir,{recursive:true,force:true}); }
});
