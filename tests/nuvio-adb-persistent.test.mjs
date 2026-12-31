import test from 'node:test';
import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { createRequire } from 'node:module';
const { Transport,endpoint }=createRequire(import.meta.url)('../tools/nuvio-adb.cjs');
function packet(cmd,a,b,data=''){
  const d=Buffer.from(data),h=Buffer.alloc(24);h.write(cmd);h.writeUInt32LE(a,4);h.writeUInt32LE(b,8);
  h.writeUInt32LE(d.length,12);h.writeUInt32LE(((h.readUInt32LE(0)^-1)>>>0),20);return Buffer.concat([h,d]);
}
function fixture(){
  let connections=0;const opens=[];const sockets=[];
  class Socket extends EventEmitter{
    destroyed=false;
    write(p){
      const cmd=p.toString('ascii',0,4),id=p.readUInt32LE(4);
      if(cmd==='CNXN')queueMicrotask(()=>this.emit('data',packet('CNXN',0x01000000,4096)));
      if(cmd==='OPEN'){
        opens.push({id,uri:p.subarray(24).toString()});
        if(this.hold)return;
        queueMicrotask(()=>{
          this.emit('data',Buffer.concat([packet('OKAY',9,id),packet('WRTE',9,id,this.bad?'Status: error\n':'Status: ok\nActivity: com.nuvio.app/.Main\n')]));
          this.emit('data',packet('CLSE',9,id));
        });
      }
    }
    destroy(){this.destroyed=true;this.emit('close');}
    setKeepAlive(){}
  }
  const t=new Transport({host:'192.168.0.1',port:5555},'', '',()=>{
    connections++;const s=new Socket();sockets.push(s);queueMicrotask(()=>s.emit('connect'));return s;
  });
  return {t,opens,sockets,count:()=>connections};
}
const step=()=>new Promise(r=>setImmediate(r));
const launch=(t,uri='nuvio://movie/tt0133093')=>new Promise(r=>t.launch(uri,r));
test('prewarm and two titles reuse one ADB handshake and distinct streams',async()=>{
  const f=fixture();try{
    f.t.start();await step();assert.equal(f.t.ready,true);
    assert.equal(await launch(f.t),true);
    assert.equal(await launch(f.t,'nuvio://series/tt4158110'),true);
    assert.equal(f.count(),1);assert.deepEqual(f.opens.map(x=>x.id),[1,2]);
  }finally{f.t.stop();}
});
test('disconnect during launch fails without replay, next request opens new transport',async()=>{
  const f=fixture();try{
    f.t.start();await step();f.sockets[0].hold=true;
    const pending=launch(f.t);f.sockets[0].destroy();
    assert.equal(await pending,false);assert.equal(f.opens.length,1);
    assert.equal(await launch(f.t),true);assert.equal(f.count(),2);assert.equal(f.opens.length,2);
  }finally{f.t.stop();}
});
test('invalid URIs are rejected and Android launch failure does not report success',async()=>{
  const f=fixture();try{
    assert.equal(await launch(f.t,'nuvio://movie/tt1234567;id'),false);assert.equal(f.count(),0);
    f.t.start();await step();f.sockets[0].bad=true;
    assert.equal(await launch(f.t),false);assert.equal(f.count(),1);
  }finally{f.t.stop();}
});
test('endpoint retains private-network restriction',()=>{
  assert.deepEqual(endpoint('', '10.42.0.5','5555'),{host:'10.42.0.5',port:5555});
  assert.throws(()=>endpoint('', '8.8.8.8','5555'));assert.throws(()=>endpoint('', '10.42.0.5','0'));
});


test('idle connection automatically recovers without launching a title',async()=>{
  const f=fixture();try{
    f.t.start();await step();f.t.backoff=10;f.sockets[0].destroy();
    await new Promise(r=>setTimeout(r,50));
    assert.equal(f.count(),2);assert.equal(f.t.ready,true);assert.equal(f.opens.length,0);
  }finally{f.t.stop();}
});
