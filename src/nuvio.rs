//! Nuvio account stacks. Network and Android handover run off the SDL thread.
use crate::{state::{State,Target,SettingsLevel},stacks::{StackItem,StackConfig}};
use serde_json::{Value,json};
use std::{path::{Path,PathBuf},sync::{OnceLock,Mutex,mpsc,atomic::{AtomicU64,Ordering}},time::{Instant,Duration,SystemTime,UNIX_EPOCH},thread,fs};
pub const COLLECTIONS: [(&str,&str);2] = [("continue","Nuvio · Continue watching"),("library","Nuvio · Saved library")];
#[derive(Default)]
pub struct Ui {
    pub code: String, pub qr: Vec<Vec<bool>>, pub status: String,
    pub profiles: Vec<(u32,String)>, pub linked: bool, pub busy: bool,
    initialized: bool, refreshing: bool, last: Option<Instant>, generation:u64,
    launching:bool,
    adb_target: Option<AdbTarget>,
}
enum Update { Code(String,String), Profiles(Vec<(u32,String)>), Rows(u32,Vec<StackItem>,Vec<StackItem>), Failure(String), Launch(Option<u8>) }
type Msg=(u64,Update);
fn channel()-> &'static (mpsc::Sender<Msg>,Mutex<mpsc::Receiver<Msg>>) {
    static C:OnceLock<(mpsc::Sender<Msg>,Mutex<mpsc::Receiver<Msg>>)>=OnceLock::new();
    C.get_or_init(||{let (s,r)=mpsc::channel();(s,Mutex::new(r))})
}
static GENERATION:AtomicU64=AtomicU64::new(0);
static SESSION_LOCK:Mutex<()>=Mutex::new(());
fn current(g:u64)->bool { GENERATION.load(Ordering::SeqCst)==g }
fn emit(g:u64,u:Update){let _=channel().0.send((g,u));}
fn agent()->ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).max_redirects(0).proxy(None).build().new_agent() }
const BASE:&str="https://api.nuvio.tv";
fn parse(mut r:ureq::http::Response<ureq::Body>)->Option<Value>{
    serde_json::from_str(&r.body_mut().with_config().limit(2*1024*1024).read_to_string().ok()?).ok()
}
fn get(a:&ureq::Agent,url:&str)->Option<Value>{parse(a.get(url).call().ok()?)}
fn post(a:&ureq::Agent,path:&str,key:&str,token:&str,body:Value)->Option<Value>{
    parse(a.post(&format!("{BASE}{path}")).header("apikey",key).header("Authorization",&format!("Bearer {token}")).header("Content-Type","application/json").send(body.to_string().as_bytes()).ok()?)
}
fn key(a:&ureq::Agent)->Option<String>{
    let v=get(a,&format!("{BASE}/.well-known/nuvio"))?;
    if v["backend_url"].as_str()!=Some(BASE){return None}
    Some(v["publishable_key"].as_str()?.to_owned())
}
fn file(p:&Path)->PathBuf{p.with_file_name("nuvio-session.json")}
fn now()->u64{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()}
fn save(p:&Path,v:&Value,g:u64)->Option<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let _lock=SESSION_LOCK.lock().ok()?;
    if !current(g){return None}
    let tmp=p.with_extension("tmp");
    let _=fs::remove_file(&tmp);
    let mut f=fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).ok()?;
    f.write_all(v.to_string().as_bytes()).ok()?;
    f.sync_all().ok()?;
    fs::rename(tmp,p).ok()
}
fn session(a:&ureq::Agent,k:&str,p:&Path,g:u64)->Option<String>{
    let s:Value=serde_json::from_slice(&fs::read(p).ok()?).ok()?;
    if s["expires_at"].as_u64().unwrap_or(0)>now()+120 {return Some(s["access_token"].as_str()?.into())}
    let mut v=post(a,"/auth/v1/token?grant_type=refresh_token",k,k,json!({"refresh_token":s["refresh_token"]}))?;
    v["expires_at"]=json!(now()+v["expires_in"].as_u64().unwrap_or(1800));
    save(p,&v,g)?;
    Some(v["access_token"].as_str()?.into())
}
fn rpc(a:&ureq::Agent,k:&str,t:&str,name:&str,v:Value)->Option<Value>{post(a,&format!("/rest/v1/rpc/{name}"),k,t,v)}
fn profiles(a:&ureq::Agent,k:&str,t:&str)->Option<Vec<(u32,String)>>{
    let p=rpc(a,k,t,"sync_pull_profiles",json!({}))?;
    let l=rpc(a,k,t,"sync_pull_profile_locks",json!({}))?;
    let locks=l.as_array()?;
    Some(p.as_array()?.iter().filter_map(|v|{
        let id=u32::try_from(v["profile_index"].as_u64()?).ok()?;
        if !locks.iter().any(|l|l["profile_index"].as_u64()==Some(id as u64)&&l["pin_enabled"].as_bool()==Some(false)) || v["pin_enabled"].as_bool()==Some(true){return None}
        Some((id,v["name"].as_str()?.to_owned()))
    }).take(6).collect())
}
fn pair(p:&Path,g:u64)->Option<Vec<(u32,String)>>{
    let a=agent();let k=key(&a)?;
    if p.exists(){let t=session(&a,&k,p,g)?;return profiles(&a,&k,&t)}
    let nonce=crate::phone_link::random_hex();
    let v=rpc(&a,&k,&k,"start_device_login_session",json!({"p_device_nonce":nonce,"p_device_name":"Luma Extended","p_device_type":"tv","p_redirect_base_url":"https://nuvio.tv/link"}))?;
    let v=v.as_array().and_then(|a|a.first()).unwrap_or(&v);
    let code=v["device_code"].as_str()?;
    let uri=v["verification_uri_complete"].as_str()?;
    if !uri.starts_with("https://nuvio.tv/"){return None}
    emit(g,Update::Code(v["user_code"].as_str()?.into(),uri.into()));
    let step=Duration::from_secs(v["poll_interval_seconds"].as_u64().unwrap_or(5).clamp(2,15));
    let start=Instant::now();
    while current(g)&&start.elapsed()<Duration::from_secs(600){
        thread::sleep(step);
        if !current(g){return None}
        let v=rpc(&a,&k,&k,"poll_tv_login_session",json!({"p_code":code,"p_device_nonce":nonce}))?;
        let v=v.as_array().and_then(|a|a.first()).unwrap_or(&v);
        match v["status"].as_str()? {
            "pending"=>continue,
            "approved"=>{
                if !current(g){return None}
                let mut v=post(&a,"/functions/v1/tv-logins-exchange",&k,&k,json!({"code":code,"device_nonce":nonce}))?;
                v["expires_at"]=json!(now()+v["expires_in"].as_u64().unwrap_or(1800));
                let t=v["access_token"].as_str()?.to_owned();
                v["refresh_token"].as_str()?;
                save(p,&v,g)?;
                return profiles(&a,&k,&t)
            },_=>return None
        }
    }
    None
}
fn media_id(v:&Value)->Option<(i64,String,String)> {
    let id=v["content_id"].as_str()?;
    let digits=id.strip_prefix("tt")?;
    if !(7..=12).contains(&digits.len())||!digits.bytes().all(|b|b.is_ascii_digit()){return None}
    let ty=match v["content_type"].as_str()?{"movie"=>"movie","series"|"tv"=>"series",_=>return None};
    let n=digits.parse::<i64>().ok()?;
    if format!("{n:07}")!=digits{return None}
    Some((n*2+i64::from(ty=="series"),id.into(),ty.into()))
}
fn cards(a:&ureq::Agent,cache:&Path,rows:&[Value],library:&[Value],progress:bool,g:u64)->Vec<StackItem>{
    let mut out=Vec::new();
    for v in rows {
        if !current(g)||out.len()>=20{break}
        if progress {
            let pos=v["position"].as_f64().unwrap_or(0.);
            let dur=v["duration"].as_f64().unwrap_or(0.);
            if pos<=0.||dur<=0.||pos/dur>=0.95{continue}
        }
        let Some((id,imdb,ty))=media_id(v) else {continue};
        if out.iter().any(|i:&StackItem|i.id==id){continue}
        let m=library.iter().find(|l|l["content_id"]==v["content_id"]).unwrap_or(v);
        let meta=if m["name"].as_str().is_none(){get(a,&format!("https://v3-cinemeta.strem.io/meta/{ty}/{imdb}.json")).unwrap_or_default()}else{Value::Null};
        let title=m["name"].as_str().or_else(||meta["meta"]["name"].as_str()).unwrap_or(&imdb).to_owned();
        // Fixed public poster host, never send account credentials to artwork providers.
        let poster=crate::media::download_as(a,cache,&imdb,&format!("https://images.metahub.space/poster/medium/{imdb}/img"));
        out.push(StackItem{title,poster,id});
    }
    out
}
fn rows(p:&Path,profile:u32,g:u64)->Option<(Vec<StackItem>,Vec<StackItem>)>{
    let a=agent();let k=key(&a)?;let t=session(&a,&k,p,g)?;
    if !profiles(&a,&k,&t)?.iter().any(|v|v.0==profile){return None}
    let w=rpc(&a,&k,&t,"sync_pull_watch_progress",json!({"p_profile_id":profile,"p_limit":200}))?;
    let l=rpc(&a,&k,&t,"sync_pull_library",json!({"p_profile_id":profile,"p_limit":100,"p_offset":0}))?;
    let mut w=w.as_array()?.clone();let l=l.as_array()?;
    w.sort_by_key(|v|std::cmp::Reverse(v["last_watched"].as_i64().unwrap_or(0)));
    let cache=p.with_file_name("nuvio-posters");fs::create_dir_all(&cache).ok()?;
    Some((cards(&a,&cache,&w,l,true,g),cards(&a,&cache,l,l,false,g)))
}
fn clear_rows(s:&mut State){for (i,stack) in s.preferences.stacks.iter().enumerate(){if stack.source=="nuvio"{if let Some(v)=s.stack_items.get_mut(i){v.clear()}}}}
pub fn link(s:&mut State,p:&Path){
    if s.nuvio.status=="Signing out…"{return}
    cancel(s);
    s.nuvio.busy=true;s.nuvio.status="Connecting to Nuvio…".into();s.nuvio.profiles.clear();
    let g=s.nuvio.generation;let p=file(p);
    thread::spawn(move||match pair(&p,g){Some(v)=>emit(g,Update::Profiles(v)),None=>emit(g,Update::Failure("Nuvio sign-in could not complete. Try again or sign out.".into()))});
}
pub fn cancel(s:&mut State){if s.nuvio.launching {s.nuvio.launching=false;s.launching=false;}s.nuvio.generation=GENERATION.fetch_add(1,Ordering::SeqCst)+1;s.nuvio.busy=false;s.nuvio.refreshing=false;s.nuvio.code.clear();s.nuvio.qr.clear();s.nuvio.last=None;}
pub fn select(s:&mut State,p:&Path,i:usize){
    let Some((id,_))=s.nuvio.profiles.get(i) else{return};
    s.preferences.nuvio_profile=Some(*id);clear_rows(s);s.nuvio.last=None;
    let mut first=None;
    for (collection,_) in COLLECTIONS {
        if let Some(i)=s.preferences.stacks.iter().position(|v|v.source=="nuvio"&&v.collection==collection){first=first.or(Some(i));continue}
        let mut stack=StackConfig{source:"nuvio".into(),collection:collection.into(),..Default::default()};
        stack.name=crate::stacks::row_title(&stack);first=first.or(Some(s.preferences.stacks.len()));s.preferences.stacks.push(stack);s.stack_items.push(vec![]);
    }
    let _=crate::storage::save(p,&s.preferences);
    if let Some(i)=first{s.server_linked(i)}
    s.notify("Nuvio profile connected");
}
pub fn sign_out(s:&mut State,p:&Path){
    cancel(s);let p2=file(p);
    s.preferences.nuvio_profile=None;clear_rows(s);s.nuvio.profiles.clear();s.nuvio.linked=false;s.nuvio.busy=false;s.change_focus(Target::NuvioNewCode);
    let _=crate::storage::save(p,&s.preferences);
    let _guard=SESSION_LOCK.lock().unwrap();
    let ok=match fs::remove_file(&p2){Ok(())=>true,Err(e)=>e.kind()==std::io::ErrorKind::NotFound};
    let _=fs::remove_file(p2.with_extension("tmp"));
    s.nuvio.status=if ok{"Signed out".into()}else{"Could not remove session; retry sign out".into()};
    s.nuvio.linked=!ok;
}
pub fn refresh(s:&mut State){s.nuvio.last=None;}
pub fn custom_apps(s:&State)->Vec<&crate::model::App>{
    let mut apps:Vec<_>=s.inventory.apps.iter().filter(|a|crate::model::valid_app_id(&a.id)&&a.id!=crate::platform::APP_ID&&a.id!=crate::platform::HOME_ID&&!a.id.starts_with("com.webos.app.hdmi")&&!crate::scroll_preview::is_placeholder(&a.id)).collect();
    apps.sort_by_cached_key(|a|a.title.to_lowercase());apps
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct AdbTarget {
    dir: PathBuf,
    address: Option<(std::net::Ipv4Addr,u16)>,
    hdmi: Option<u8>,
}
struct AdbHelper {
    child: std::process::Child,
    input: std::process::ChildStdin,
    replies: mpsc::Receiver<String>,
}
impl AdbHelper {
    fn start(target:&AdbTarget)->Option<Self>{
        use std::{io::{BufRead,BufReader},process::{Command,Stdio}};
        let script=std::env::current_exe().ok()?.parent()?.join("assets/nuvio-adb.cjs");
        let mut cmd=Command::new("/usr/bin/node");
        cmd.arg(script).arg(&target.dir).arg("--worker")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        if let Some((host,port))=target.address{cmd.arg(host.to_string()).arg(port.to_string());}
        if target.hdmi==Some(1){cmd.env("LUMA_CEC_HDMI","1");}else{cmd.env_remove("LUMA_CEC_HDMI");}
        let mut child=cmd.spawn().ok()?;
        let input=child.stdin.take()?;
        let output=child.stdout.take()?;
        let (tx,replies)=mpsc::channel();
        thread::spawn(move||{
            for line in BufReader::new(output).lines(){
                let Ok(line)=line else{break};
                if tx.send(line).is_err(){break}
            }
        });
        Some(Self{child,input,replies})
    }
    fn alive(&mut self)->bool{matches!(self.child.try_wait(),Ok(None))}
    // None means the IPC connection is unusable; don't replay the launch.
    fn launch(&mut self,uri:&str)->Option<bool>{
        use std::io::Write;
        writeln!(self.input,"{uri}").ok()?;
        self.input.flush().ok()?;
        match self.replies.recv_timeout(Duration::from_secs(48)).ok()?.as_str(){
            "OK"=>Some(true), "FAIL"=>Some(false), _=>None
        }
    }
}
impl Drop for AdbHelper {
    fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}
}
enum AdbRequest{
    Configure(Option<AdbTarget>),
    Launch(AdbTarget,String,u64,u8),
}
fn adb_worker()-> &'static mpsc::Sender<AdbRequest>{
    static WORKER:OnceLock<mpsc::Sender<AdbRequest>>=OnceLock::new();
    WORKER.get_or_init(||{
        let (tx,rx)=mpsc::channel();
        thread::spawn(move||{
            let mut target:Option<AdbTarget>=None;
            let mut helper:Option<AdbHelper>=None;
            while let Ok(request)=rx.recv(){
                match request{
                    AdbRequest::Configure(next)=>{
                        if target!=next{helper=None;target=next;}
                        if let Some(t)=target.as_ref(){
                            if helper.as_mut().is_none_or(|h|!h.alive()){helper=AdbHelper::start(t);}
                        }
                    }
                    AdbRequest::Launch(next,uri,g,port)=>{
                        if !current(g){continue}
                        if target.as_ref()!=Some(&next){helper=None;target=Some(next.clone());}
                        if helper.as_mut().is_none_or(|h|!h.alive()){helper=AdbHelper::start(&next);}
                        let result=helper.as_mut().and_then(|h|h.launch(&uri));
                        if result.is_none(){helper=None;}
                        emit(g,Update::Launch((result==Some(true)).then_some(port)));
                    }
                }
            }
        });
        tx
    })
}
fn adb_target(s:&State,p:&Path)->Option<AdbTarget>{
    use crate::nuvio_destination::{Mode,parse_address};
    let config=&s.preferences.nuvio_destination;
    if config.mode!=Mode::Android||!s.nuvio.linked||s.preferences.nuvio_profile.is_none()
        ||!s.preferences.stacks.iter().any(|r|r.source=="nuvio"&&r.show){return None}
    let address=if config.address.is_empty(){None}else{Some(parse_address(&config.address)?)};
    let dir=p.with_file_name("nuvio-adb");
    let legacy=fs::read_to_string(dir.join("hdmi")).ok();
    Some(AdbTarget{dir,address,hdmi:config.port(legacy.as_deref())})
}
pub fn launch(s:&mut State,p:&Path,id:i64,platform:&crate::platform::Platform){
    use crate::nuvio_destination::{Mode,NATIVE_ID,parse_address,title_uri};
    use crate::platform::Request;
    if s.nuvio.launching||s.launching{return}
    let Some(uri)=title_uri(id) else{s.notify("Invalid Nuvio title");return};
    let config=s.preferences.nuvio_destination.clone();
    let p=p.with_file_name("nuvio-adb");
    match config.mode {
        Mode::Native | Mode::App => {
            let app=if config.mode==Mode::Native {NATIVE_ID} else {&config.app};
            if !custom_apps(s).iter().any(|a|a.id==app){s.notify("Playback app not installed — select an app in Nuvio settings");return}
            s.launching=true;
            if config.mode==Mode::Native || config.app_deep_link {platform.send(Request::NuvioTitle(app.to_owned(),uri));}
            else {platform.send(Request::Launch(app.to_owned()));}
            return
        }
        Mode::Hdmi | Mode::Android => {}
    }
    let legacy=fs::read_to_string(p.join("hdmi")).ok();
    let Some(port)=config.port(legacy.as_deref()) else{s.notify("Select an HDMI input in Nuvio playback settings");return};
    if config.mode==Mode::Hdmi {
        s.launching=true;platform.send(Request::Launch(format!("com.webos.app.hdmi{port}")));return
    }
    let address=if config.address.is_empty(){None}else if let Some(address)=parse_address(&config.address){Some(address)}else{s.notify("Invalid Android LAN address");return};
    s.nuvio.launching=true;s.launching=true;
    let g=s.nuvio.generation;
    if adb_worker().send(AdbRequest::Launch(AdbTarget{dir:p,address,hdmi:Some(port)},uri,g,port)).is_err(){
        emit(g,Update::Launch(None));
    }
}
pub fn tick(s:&mut State,p:&Path,platform:&crate::platform::Platform,visible:bool){
    if !s.nuvio.initialized {s.nuvio.initialized=true;s.nuvio.linked=file(p).exists();}
    let target=adb_target(s,p);
    if target!=s.nuvio.adb_target{
        s.nuvio.adb_target=target.clone();
        let _=adb_worker().send(AdbRequest::Configure(target));
    }
    while let Ok((g,u))=channel().1.lock().unwrap().try_recv(){
        if g!=s.nuvio.generation {continue}
        s.dirty=true;
        match u {
            Update::Code(code,uri)=>{s.nuvio.code=code;s.nuvio.qr=crate::phone_link::qr_matrix(&uri);s.nuvio.status="Waiting for approval on your phone…".into();}
            Update::Profiles(v)=>{s.nuvio.linked=true;s.nuvio.busy=false;s.nuvio.code.clear();s.nuvio.qr.clear();s.nuvio.status=if v.is_empty(){"No unlocked profiles found".into()}else{"Choose your Nuvio profile".into()};s.nuvio.profiles=v;if s.settings_level==SettingsLevel::NuvioLink&&!s.nuvio.profiles.is_empty(){s.change_focus(Target::NuvioProfile(0))}}
            Update::Rows(id,a,b)=>{s.nuvio.refreshing=false;if s.preferences.nuvio_profile==Some(id){for(i,stack) in s.preferences.stacks.iter().enumerate(){if stack.source=="nuvio"{if s.stack_items.len()<=i{s.stack_items.resize(i+1,vec![])}s.stack_items[i]=if stack.collection=="continue"{a.clone()}else{b.clone()}}}}}
            Update::Failure(msg)=>{if s.nuvio.refreshing{clear_rows(s);}s.nuvio.busy=false;s.nuvio.refreshing=false;s.nuvio.status=msg;s.nuvio.linked=file(p).exists();}
            Update::Launch(port)=>{s.nuvio.launching=false;s.launching=false;if let Some(port)=port{ s.launching=true;platform.send(crate::platform::Request::Launch(format!("com.webos.app.hdmi{port}")));}else{s.notify("Nuvio launch failed: check Android box, ADB settings and key");}}
        }
    }
    if visible&&s.page==crate::state::Page::Home&&!s.nuvio.busy&&!s.nuvio.refreshing&&s.nuvio.linked&&s.preferences.stacks.iter().any(|r|r.source=="nuvio"&&r.show)&&s.nuvio.last.is_none_or(|t|t.elapsed()>=Duration::from_secs(300)){
        if let Some(id)=s.preferences.nuvio_profile {
            s.nuvio.last=Some(Instant::now());s.nuvio.refreshing=true;let p=file(p);let g=s.nuvio.generation;
            thread::spawn(move||match rows(&p,id,g){Some((a,b))=>emit(g,Update::Rows(id,a,b)),None=>emit(g,Update::Failure("Nuvio sync unavailable; check account in Settings".into()))});
        }
    }
}
#[cfg(test)] mod tests {use super::*;#[test]fn hdmi_config(){assert_eq!(crate::nuvio_destination::parse_hdmi("3\n"),Some(3));for v in ["","0","5","-1","1;bad"] {assert_eq!(crate::nuvio_destination::parse_hdmi(v),None)}}#[test]fn deep_links(){let v=json!({"content_id":"tt0133093","content_type":"movie"});let (id,_,_)=media_id(&v).unwrap();assert_eq!(crate::nuvio_destination::title_uri(id).as_deref(),Some("nuvio://movie/tt0133093"));assert!(media_id(&json!({"content_id":"tt1;bad","content_type":"movie"})).is_none());}}
