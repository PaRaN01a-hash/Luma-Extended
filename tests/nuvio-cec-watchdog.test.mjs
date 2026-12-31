import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import helper from '../tools/nuvio-adb.cjs';
const {cecHealth,Watchdog}=helper;
function dump({available=true,active=true,tv=true,enabled=1,history=''}={}){
 return 'mIsCecAvailable: '+available+'\nCEC settings:\n  hdmi_cec_enabled (int): '+enabled+' (default: 1) [modifiable]\n  HdmiCecLocalDevice #4:\n    isActiveSource(): '+active+'\n  mDeviceInfos:\n'+(tv?'    CEC: logical_address: 0x00 device_type: 0 physical_address: 0x0000\n':'')+'    CEC: logical_address: 0x04 device_type: 4\nmCecController:\n  CEC message history:\n'+history+'\nLUMA_CEC_NOW=2026-12-27 08:08:00\n';
}
const fail=(time)=>'    [S] time=2026-12-27 '+time+' message=<Give Physical Address> 40:83 (FAIL, FAIL)\n';
test('healthy, unavailable, inactive, missing TV, disabled and malformed states',()=>{
 assert.equal(cecHealth(dump()).healthy,true);
 assert.equal(cecHealth(dump({available:false})).healthy,false);
 assert.equal(cecHealth(dump({active:false})).healthy,false);
 assert.equal(cecHealth(dump({tv:false})).healthy,false);
 assert.equal(cecHealth(dump({enabled:0})),null);
 assert.equal(cecHealth('error'),null);
});
test('recent TV failures are distinguished from stale history and new TV responses',()=>{
 const history=fail('08:06:00')+fail('08:07:00');
 assert.deepEqual(cecHealth(dump({history})),{healthy:false,recent:2});
 assert.equal(cecHealth(dump({history:fail('07:06:00')+fail('07:07:00')})).healthy,true);
 assert.equal(cecHealth(dump({history:history+'    [R] time=2026-12-27 08:07:30 message=<Device Vendor Id> 0F:87:00:E0:91\n'})).healthy,true);
});
function fixture(probe=dump({active:false,tv:false}),reset=dump()){
 let clock=0,app='com.webos.app.hdmi1';
 const calls=[];
 const t={ready:true,req:null,cec(kind,done){calls.push(kind);done(kind==='probe'?probe:reset);}};
 const w=new Watchdog(t,async()=>app,()=>clock);
 return {w,t,calls,at:async (n)=>{clock=n;await w.tick();},app:(a)=>{app=a;}};
}
test('waits for selected input to settle, resets once, verifies, and enforces cooldown across visits',async()=>{
 const f=fixture();await f.at(0);await f.at(2999);assert.deepEqual(f.calls,[]);
 await f.at(3000);assert.deepEqual(f.calls,['probe','reset']);assert.equal(f.w.lastResult.healthy,true);
 await f.at(95000);assert.equal(f.calls.length,2);
 f.app('com.webos.app.hdmi3');await f.at(96000);f.app('com.webos.app.hdmi1');await f.at(97000);await f.at(100000);assert.equal(f.calls.length,4);
 f.app('com.webos.app.hdmi3');await f.at(101000);f.app('com.webos.app.hdmi1');await f.at(102000);await f.at(105000);assert.equal(f.calls.length,4);
 await f.at(160000);assert.equal(f.calls.length,6);
});
test('healthy, disabled, non-target HDMI and unknown foreground never reset',async()=>{
 for(const data of [dump(),dump({enabled:0}),'bad']){
  const f=fixture(data);await f.at(0);await f.at(3000);assert.deepEqual(f.calls,['probe']);
 }
 const f=fixture();f.app('com.webos.app.hdmi3');await f.at(0);await f.at(5000);f.app(null);await f.at(9000);assert.deepEqual(f.calls,[]);
});
test('failed or ambiguous recovery is not retried while selected',async()=>{
 const f=fixture(dump({available:false}),null);await f.at(0);await f.at(3000);await f.at(120000);
 assert.deepEqual(f.calls,['probe','reset']);assert.equal(f.w.lastResult,null);
});
test('foreground recheck cancels recovery if input changed during probe',async()=>{
 const f=fixture();const orig=f.t.cec;f.t.cec=(kind,done)=>{orig(kind,done);f.app('com.webos.app.hdmi3');};
 await f.at(0);await f.at(3000);assert.deepEqual(f.calls,['probe']);
});
test('active ADB launch is never interrupted',async()=>{
 const f=fixture();f.t.req={};await f.at(0);await f.at(3000);assert.deepEqual(f.calls,[]);
 f.t.req=null;await f.at(5000);assert.deepEqual(f.calls,['probe','reset']);
});
test('CEC transport accepts only fixed commands and reset includes restoration, waits and verification',()=>{
 const commands=[];const t=new helper.Transport({host:'10.42.0.5',port:5555},'','');
 t.request=(cmd,done)=>{commands.push(cmd);done('ok');};
 t.cec('probe',()=>{});t.cec('reset',()=>{});t.cec('arbitrary',v=>assert.equal(v,null));
 assert.equal(commands.length,2);
 assert.match(commands[0],/^dumpsys hdmi_control; date /);
 assert.match(commands[1],/set hdmi_cec_enabled 0; sleep 3; cmd hdmi_control cec_setting set hdmi_cec_enabled 1/);
 assert.match(commands[1],/sleep 5; dumpsys hdmi_control/);
 assert.doesNotMatch(commands[1],/one_touch_play|am start|reboot|power_control_mode/);
});
test('queued Nuvio launch takes precedence over CEC probe',async()=>{
 const f=fixture();f.t.launchPending=true;await f.at(0);await f.at(3000);assert.deepEqual(f.calls,[]);
 f.t.launchPending=false;await f.at(5000);assert.deepEqual(f.calls,['probe','reset']);
});

test('CEC recovery requires explicit per-device opt-in and HDMI 1',()=>{
 const dir=mkdtempSync(join(tmpdir(),'luma-cec-'));
 try {
  const address={host:'10.42.0.5',port:5555};
  const enabled=(a=address,hdmi='1')=>helper.watchdogEnabled(dir,a,hdmi);
  assert.equal(enabled(),false);
  writeFileSync(join(dir,'cec-watchdog.enabled'),'1');
  assert.equal(enabled(),false);
  writeFileSync(join(dir,'cec-watchdog.enabled'),'10.42.0.5:5555\n');
  assert.equal(enabled(),true);
  assert.equal(enabled(address,'2'),false);
  assert.equal(enabled(address,''),false);
  assert.equal(enabled({host:'10.42.0.6',port:5555}),false);
  assert.equal(enabled({host:'10.42.0.5',port:5556}),false);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
