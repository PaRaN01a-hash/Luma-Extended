"use strict";
var net=require("net"),fs=require("fs"),crypto=require("crypto"),path=require("path"),execFile=require("child_process").execFile;
function endpoint(dir, overrideHost, overridePort) {
  var host=overrideHost === undefined ? fs.readFileSync(path.join(dir,"host"),"utf8").trim() : overrideHost;
  var a=host.split(".").map(Number);
  if(net.isIP(host)!==4 || !(a[0]===10 || (a[0]===172 && a[1]>=16 && a[1]<=31) || (a[0]===192 && a[1]===168))) throw new Error("Configure a private LAN IPv4 ADB host");
  var value="5555";
  if(overrideHost !== undefined) value=overridePort === undefined ? "5555" : overridePort;
  else try {value=fs.readFileSync(path.join(dir,"port"),"utf8").trim()} catch(e) {if(e.code!=="ENOENT") throw e}
  if(!/^[0-9]{1,5}$/.test(value) || Number(value)<1 || Number(value)>65535) throw new Error("Invalid ADB port");
  return {host:host,port:Number(value)};
}

// ADB transport is kept open between independently numbered shell streams.
// Only validated Nuvio URIs and fixed opt-in CEC watchdog commands are sent.
function Transport(address,key,pub,connect) {
  this.address=address;this.key=key;this.pub=pub;
  this.connect=connect||net.connect;this.sock=null;this.ready=false;this.req=null;
  this.next=1;this.closed=false;this.backoff=1000;this.retry=null;this.handshake=null;
}
Transport.prototype.start=function(){
  var self=this;
  if(this.closed||this.sock)return;
  clearTimeout(this.retry);this.retry=null;
  var s=this.connect(this.address.port,this.address.host),pending=Buffer.alloc(0),auth=0;
  this.sock=s;this.ready=false;
  if(s.setKeepAlive)s.setKeepAlive(true,10000);
  function fail(){if(self.sock===s)self.drop();}
  this.handshake=setTimeout(fail,8000);
  s.on("error",fail);s.on("close",fail);
  s.on("connect",function(){if(self.sock===s)self.packet("CNXN",0x01000000,4096,"host::\0");});
  s.on("data",function(chunk){
    if(self.sock!==s)return;
    pending=Buffer.concat([pending,chunk]);
    while(pending.length>=24&&self.sock===s){
      var n=pending.readUInt32LE(12),a=pending.readUInt32LE(4),b=pending.readUInt32LE(8);
      if(n>1048576||((pending.readUInt32LE(0)^-1)>>>0)!==pending.readUInt32LE(20))return fail();
      if(pending.length<24+n)return;
      var cmd=pending.toString("ascii",0,4),d=pending.slice(24,24+n);pending=pending.slice(24+n);
      if(!self.ready){
        if(cmd==="AUTH"&&a===1&&d.length===20){
          try {
            if(auth++===0){
              var sig=crypto.privateEncrypt({key:self.key,padding:crypto.constants.RSA_PKCS1_PADDING},Buffer.concat([Buffer.from("3021300906052b0e03021a05000414","hex"),d]));
              self.packet("AUTH",2,0,sig);
            }else if(auth===2)self.packet("AUTH",3,0,self.pub+"\0");
            else return fail();
          }catch(e){return fail();}
        }else if(cmd==="CNXN"){
          clearTimeout(self.handshake);self.handshake=null;self.ready=true;self.backoff=1000;self.sendRequest();
        }else return fail();
        continue;
      }
      var r=self.req;
      if(!r||!r.sent||b!==r.id)continue;
      if(cmd==="OKAY"){if(r.remote&&r.remote!==a)return fail();r.remote=a;}
      else if(cmd==="WRTE"){
        if(!a||(r.remote&&r.remote!==a))return fail();
        r.remote=a;r.output+=d.toString();
        if(r.output.length>262144)return fail();
        self.packet("OKAY",r.id,a);
      }else if(cmd==="CLSE"){
        if(r.remote&&a!==r.remote)return fail();
        if(a)self.packet("CLSE",r.id,a);
        self.finish(r.output);
      }
    }
  });
};
Transport.prototype.packet=function(cmd,a,b,data){
  var d=Buffer.from(data||""),h=Buffer.alloc(24),sum=0;
  h.write(cmd,0,4,"ascii");h.writeUInt32LE(a,4);h.writeUInt32LE(b,8);h.writeUInt32LE(d.length,12);
  for(var i=0;i<d.length;i++)sum+=d[i];
  h.writeUInt32LE(sum>>>0,16);h.writeUInt32LE((h.readUInt32LE(0)^-1)>>>0,20);
  this.sock.write(Buffer.concat([h,d]));
};
Transport.prototype.launch=function(uri,done){
  if(this.closed||this.req||!/^nuvio:\/\/(movie|series)\/tt[0-9]{7,12}$/.test(uri||""))return done(false);
  this.request("am start -W -a android.intent.action.VIEW -d "+uri,function(output){
    done(typeof output==="string"&&/Status: ok/.test(output)&&/Activity: com\.nuvio\./.test(output));
  });
};
var CEC_PROBE="dumpsys hdmi_control; date '+LUMA_CEC_NOW=%Y-%m-%d %H:%M:%S'";
 // One fixed shell transaction; restore CEC even if the shell exits early.
var CEC_RESET="trap 'cmd hdmi_control cec_setting set hdmi_cec_enabled 1 >/dev/null 2>&1' EXIT; trap 'exit 1' HUP INT TERM; cmd hdmi_control cec_setting set hdmi_cec_enabled 0; sleep 3; cmd hdmi_control cec_setting set hdmi_cec_enabled 1 && trap - EXIT HUP INT TERM; sleep 5; "+CEC_PROBE;
Transport.prototype.cec=function(kind,done){
  if(kind!=="probe"&&kind!=="reset")return done(null);
  this.request(kind==="probe"?CEC_PROBE:CEC_RESET,done);
};
Transport.prototype.request=function(command,done){
  if(this.closed||this.req)return done(null);
  var self=this;
  this.req={command:command,id:this.next++,remote:0,output:"",sent:false,done:done,timer:setTimeout(function(){self.drop();},18000)};
  if(this.next>0x7fffffff)this.next=1;
  if(this.ready)this.sendRequest();else this.start();
};
Transport.prototype.sendRequest=function(){
  var r=this.req;if(!r||r.sent||!this.ready)return;
  r.sent=true;this.packet("OPEN",r.id,0,"shell:"+r.command+"\0");
};
Transport.prototype.finish=function(ok){
  var r=this.req;if(!r)return;this.req=null;clearTimeout(r.timer);r.done(ok);
};
Transport.prototype.drop=function(){
  var self=this,s=this.sock;this.sock=null;this.ready=false;
  clearTimeout(this.handshake);this.handshake=null;
  if(s)s.destroy();
  this.finish(null); // Never replay an activity launch or CEC reset after an ambiguous disconnect.
  if(!this.closed&&!this.retry){this.retry=setTimeout(function(){self.retry=null;self.start();},this.backoff);this.backoff=Math.min(this.backoff*2,30000);}
};
Transport.prototype.stop=function(){this.closed=true;clearTimeout(this.retry);this.retry=null;this.drop();};
// Interpret only current status and recent failures, not old Active Source history.
function cecHealth(output){
  if(typeof output!=="string")return null;
  var enabled=output.match(/^\s*hdmi_cec_enabled \(int\): ([01])\b/m);
  var available=output.match(/^\s*mIsCecAvailable: (true|false)\s*$/m);
  if(!enabled||!available||enabled[1]!=="1")return null; // Never enable deliberately disabled CEC.
  var active=output.match(/^\s*isActiveSource\(\): (true|false)\s*$/m);
  var network=output.split(/^\s*mDeviceInfos:\s*$/m)[1];
  if(network!==undefined)network=network.split(/^\s*mCecController:/m)[0];
  var tv=typeof network==="string"&&/^\s*CEC: logical_address: 0x00\b/m.test(network);
  var clock=output.match(/^LUMA_CEC_NOW=(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)\s*$/m);
  function stamp(s){return Date.parse(s.replace(" ","T")+"Z");}
  var recent=0,at=clock?stamp(clock[1]):NaN;
  output.split(/\r?\n/).forEach(function(line){
    var m=line.match(/\[(R|S)\] time=(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d) message=(.*)/);
    if(!m||!Number.isFinite(at)||at-stamp(m[2])>180000||at<stamp(m[2]))return;
    if(m[1]==="R"&&/> 0[0-9A-F]:/i.test(m[3]))recent=0;
    else if(m[1]==="S"&&/> 40:.*\(SUCCESS\)/i.test(m[3]))recent=0;
    else if(m[1]==="S"&&/> 40:.*\(FAIL, FAIL\)/i.test(m[3]))recent++;
  });
  if(available[1]==="false")return {healthy:false,recent:recent};
  if(!active||network===undefined)return null; // Unknown format: fail closed.
  return {healthy:active[1]==="true"&&tv&&recent<2,recent:recent};
}
function foreground(){
  return new Promise(function(resolve){
    execFile("/usr/bin/luna-send",["-n","1","-w","3000","luna://com.webos.applicationManager/getForegroundAppInfo","{}"],{timeout:4000,maxBuffer:16384},function(err,out){
      if(err)return resolve(null);
      try{var v=JSON.parse(out);resolve(v.returnValue===true&&typeof v.appId==="string"?v.appId:null);}catch(e){resolve(null);}
    });
  });
}
function monotonic(){var t=process.hrtime();return t[0]*1000+t[1]/1000000;}
function Watchdog(transport,front,now){
  this.transport=transport;this.front=front||foreground;this.now=now||monotonic;
  this.entered=null;this.lastCheck=-Infinity;this.lastReset=-Infinity;
  this.attempted=false;this.busy=false;this.closed=false;
}
Watchdog.prototype.shell=function(kind){
  var t=this.transport;
  return new Promise(function(resolve){t.cec(kind,resolve);});
};
Watchdog.prototype.tick=async function(){
  if(this.closed||this.busy)return;
  this.busy=true;
  try{
    var app=await this.front(),now=this.now();
    if(this.closed)return;
    if(app!=="com.webos.app.hdmi1"){
      this.entered=null;
      if(app!==null){this.attempted=false;this.lastCheck=-Infinity;}
      return;
    }
    if(this.entered===null)this.entered=now;
    if(now-this.entered<3000||this.attempted||now-this.lastReset<60000||now-this.lastCheck<15000||this.transport.req||this.transport.launchPending||!this.transport.ready)return;
    this.lastCheck=now;
    var health=cecHealth(await this.shell("probe"));
    if(this.closed||!health||health.healthy)return;
    // Foreground can change while dumpsys runs. Never reset on a preview or other input.
    if(await this.front()!=="com.webos.app.hdmi1"||this.closed||this.transport.req||this.transport.launchPending||!this.transport.ready)return;
    this.attempted=true;this.lastReset=this.now();
    this.lastResult=cecHealth(await this.shell("reset")); // No retry even on ambiguous disconnect.
  }finally{this.busy=false;}
};
Watchdog.prototype.stop=function(){this.closed=true;};
// The marker is private local configuration, bound to the selected device.
function watchdogEnabled(dir,address,hdmi){
  if(hdmi!=="1")return false;
  try{return fs.readFileSync(path.join(dir,"cec-watchdog.enabled"),"utf8").trim()===address.host+":"+address.port;}
  catch(e){return false;}
}
module.exports={endpoint:endpoint,Transport:Transport,cecHealth:cecHealth,Watchdog:Watchdog,watchdogEnabled:watchdogEnabled};
if(require.main===module){
  var dir=process.argv[2],uri=process.argv[3],worker=uri==="--worker";
  var transport=new Transport(endpoint(dir,process.argv[4],process.argv[5]),fs.readFileSync(path.join(dir,"luma_adbkey")),fs.readFileSync(path.join(dir,"luma_adbkey.pub"),"utf8").trim());
  if(worker){
    var rl=require("readline").createInterface({input:process.stdin,terminal:false});
    // Experimental recovery is disabled unless the owner opts in for this device.
    var watchdog=watchdogEnabled(dir,transport.address,process.env.LUMA_CEC_HDMI)?new Watchdog(transport):null;
    var timer=watchdog&&setInterval(function(){watchdog.tick().catch(function(){});},2000);
    var pending=false;
    rl.on("line",function(line){
      if(pending){process.stdout.write("FAIL\n");return;}
      pending=true;transport.launchPending=true;
      function launch(){
        if(transport.req){setTimeout(launch,100);return;}
        transport.launch(line,function(ok){pending=false;transport.launchPending=false;process.stdout.write(ok?"OK\n":"FAIL\n");});
      }
      launch();
    });
    rl.on("close",function(){clearInterval(timer);if(watchdog)watchdog.stop();transport.stop();process.exit(0);});
    transport.start();
  }else transport.launch(uri,function(ok){transport.stop();process.exit(ok?0:1);});
}
