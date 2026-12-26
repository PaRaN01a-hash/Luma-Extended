"use strict";
var net=require("net"),fs=require("fs"),crypto=require("crypto"),path=require("path");
var dir=process.argv[2],uri=process.argv[3];
if(!/^nuvio:\/\/(movie|series)\/tt[0-9]{7,12}$/.test(uri||""))process.exit(2);
var key=fs.readFileSync(path.join(dir,"luma_adbkey")),pub=fs.readFileSync(path.join(dir,"luma_adbkey.pub"),"utf8").trim();
var host=fs.readFileSync(path.join(dir,"host"),"utf8").trim(); if(!host) throw new Error("Configure ADB host"); var s=net.connect(5555,host),pending=Buffer.alloc(0),auth=0,output="",done=false;
var timer=setTimeout(function(){finish(false)},18000);
function finish(ok){if(done)return;done=true;clearTimeout(timer);s.destroy();process.exit(ok?0:1)}
function packet(cmd,a,b,data){data=Buffer.from(data||"");var h=Buffer.alloc(24);h.write(cmd,0,4,"ascii");h.writeUInt32LE(a,4);h.writeUInt32LE(b,8);h.writeUInt32LE(data.length,12);var sum=0;for(var i=0;i<data.length;i++)sum+=data[i];h.writeUInt32LE(sum>>>0,16);h.writeUInt32LE((h.readUInt32LE(0)^-1)>>>0,20);s.write(Buffer.concat([h,data]))}
s.on("connect",function(){packet("CNXN",0x01000000,4096,"host::\0")});
s.on("data",function(chunk){pending=Buffer.concat([pending,chunk]);while(pending.length>=24){var n=pending.readUInt32LE(12);if(n>1048576)return finish(false);if(pending.length<24+n)return;var cmd=pending.toString("ascii",0,4),a=pending.readUInt32LE(4),d=pending.slice(24,24+n);pending=pending.slice(24+n);
if(cmd==="AUTH"&&a===1){if(auth++===0){var sig=crypto.privateEncrypt({key:key,padding:crypto.constants.RSA_PKCS1_PADDING},Buffer.concat([Buffer.from("3021300906052b0e03021a05000414","hex"),d]));packet("AUTH",2,0,sig)}else if(auth===2)packet("AUTH",3,0,pub+"\0");else return finish(false)}
else if(cmd==="CNXN")packet("OPEN",1,0,"shell:am start -W -a android.intent.action.VIEW -d "+uri+"\0");
else if(cmd==="WRTE"){output+=d.toString();if(output.length>65536)return finish(false);packet("OKAY",1,a)}
else if(cmd==="CLSE"){packet("CLSE",1,a);return finish(/Status: ok/.test(output)&&/Activity: com\.nuvio\./.test(output))}
}});
s.on("error",function(){finish(false)});s.on("close",function(){finish(false)});
