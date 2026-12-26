//! Private LAN photo transfer. The phone scales and previews first. The TV
//! validates bounded JPEG input and stores only normalized pictures.
use crate::{phone_link, state::{Page, SettingsLevel, State}};
use serde::{Deserialize, Serialize};
use std::{fs, io::{Cursor, Read, Write}, net::TcpStream, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, thread, time::{Duration, Instant}};

pub const MAX_PHOTOS: usize = 12;
const MAX_BODY: usize = 3 * 1024 * 1024;
const W: u32 = 1920;
const H: u32 = 1080;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Photo {
    pub id: String,
    pub name: String,
}
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("custom-").is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
}
fn name_clean(s: &str) -> String {
    let name: String = s.trim().chars().filter(|c| !c.is_control()).take(48).collect();
    if name.is_empty() { "Custom wallpaper".into() } else { name }
}
fn file(dir: &Path, id: &str, suffix: &str) -> PathBuf { dir.join(format!("{id}{suffix}")) }
fn load(dir: &Path) -> Vec<Photo> {
    let mut photos: Vec<Photo> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let id = path.file_stem()?.to_str()?;
            if path.extension()?.to_str()? != "json" || !valid_id(id) || entry.metadata().ok()?.len() > 4096 { return None; }
            let mut p: Photo = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
            if p.id != id || !file(dir,id,".jpg").is_file() || !file(dir,id,"-thumb.jpg").is_file() { return None; }
            p.name = name_clean(&p.name);
            Some(p)
        }).collect();
    photos.sort_by(|a,b| a.id.cmp(&b.id));
    photos.truncate(MAX_PHOTOS);
    photos
}
fn write_meta(dir: &Path, photo: &Photo) -> Result<(), String> {
    let temp = file(dir, &photo.id, ".tmp");
    fs::write(&temp, serde_json::to_vec(photo).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    fs::rename(temp, file(dir,&photo.id,".json")).map_err(|e|e.to_string())
}
fn decode(body: &[u8]) -> Result<image::DynamicImage,String> {
    if body.is_empty() || body.len()>MAX_BODY {return Err("Image is too large".into());}
    let reader=image::ImageReader::with_format(Cursor::new(body),image::ImageFormat::Jpeg);
    if reader.into_dimensions().map_err(|_|"Invalid JPEG image")? != (W,H) {
        return Err("Image must be prepared on your phone at 1920 × 1080".into());
    }
    let mut reader=image::ImageReader::with_format(Cursor::new(body),image::ImageFormat::Jpeg);
    let mut limits=image::Limits::default();
    limits.max_image_width=Some(W);
    limits.max_image_height=Some(H);
    limits.max_alloc=Some(24*1024*1024);
    reader.limits(limits);
    reader.decode().map_err(|_|"Could not decode photo".into())
}
fn jpeg(path: &Path, img: &image::DynamicImage, quality:u8) -> Result<(),String> {
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f,quality).encode_image(img).map_err(|e|e.to_string())?;
    f.sync_all().map_err(|e|e.to_string())
}
fn store(dir:&Path, name:&str, body:&[u8]) -> Result<Photo,String> {
    if load(dir).len()>=MAX_PHOTOS {return Err("Gallery full — delete a photo first".into());}
    let image=decode(body)?;
    let p=Photo{id:format!("custom-{}",phone_link::random_hex()), name:name_clean(name)};
    let result=(||{
        jpeg(&file(dir,&p.id,".jpg"),&image,90)?;
        jpeg(&file(dir,&p.id,"-thumb.jpg"),&image.thumbnail_exact(408,230),82)?;
        write_meta(dir,&p)?;
        Ok::<(),String>(())
    })();
    if let Err(e)=result {for ext in [".jpg","-thumb.jpg",".tmp",".json"] {let _=fs::remove_file(file(dir,&p.id,ext));} return Err(e)}
    Ok(p)
}
fn escape(s:&str)->String {s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&#39;")}
struct Request {method:String, path:String, content_type:String, body:Vec<u8>}
fn request(stream:&mut TcpStream,base:&str) -> Result<Request,String> {
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(3))).ok();
    let start=Instant::now();
    let mut bytes=Vec::new();
    let mut chunk=[0u8;4096];
    let header_end=loop {
        if bytes.len()>16384 || start.elapsed()>Duration::from_secs(10){return Err("Headers too large or slow".into())}
        let n=stream.read(&mut chunk).map_err(|_|"Read timeout")?;
        if n==0 {return Err("Incomplete request".into())}
        bytes.extend_from_slice(&chunk[..n]);
        if let Some(i)=bytes.windows(4).position(|x|x==b"\r\n\r\n"){break i+4}
    };
    if header_end>16384{return Err("Headers too large".into())}
    let text=std::str::from_utf8(&bytes[..header_end]).map_err(|_|"Malformed headers")?;
    let mut lines=text.split("\r\n");
    let mut first=lines.next().unwrap_or_default().split_whitespace();
    let method=first.next().unwrap_or_default().to_owned();
    let path=first.next().unwrap_or_default().to_owned();
    if !matches!(method.as_str(),"GET"|"POST") || path.len()>2048 {return Err("Invalid request".into())}
    let route=path.split('?').next().unwrap_or("");
    if route!=base && !route.strip_prefix(base).is_some_and(|rest|rest.starts_with('/')) {return Err("Invalid link".into())}
    let mut len=None;
    let mut content_type=String::new();
    for line in lines {
        if let Some((key,val))=line.split_once(':'){
            if key.eq_ignore_ascii_case("transfer-encoding"){return Err("Chunked uploads unsupported".into())}
            if key.eq_ignore_ascii_case("content-length"){
                if len.is_some(){return Err("Duplicate length".into())}
                len=Some(val.trim().parse::<usize>().map_err(|_|"Bad length")?);
            }
            if key.eq_ignore_ascii_case("content-type"){content_type=val.trim().to_owned();}
        }
    }
    let len=len.unwrap_or(0);
    if len>MAX_BODY || (method=="GET" && len!=0){return Err("Image too large".into())}
    while bytes.len()-header_end<len {
        if start.elapsed()>Duration::from_secs(12){return Err("Upload timeout".into())}
        let n=stream.read(&mut chunk).map_err(|_|"Upload timeout")?;
        if n==0{return Err("Incomplete upload".into())}
        bytes.extend_from_slice(&chunk[..n]);
    }
    Ok(Request{method,path,content_type,body:bytes[header_end..header_end+len].to_vec()})
}
fn response(stream:&mut TcpStream,status:&str,kind:&str,body:&[u8],nonce:&str){
    let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'nonce-{nonce}'; style-src 'unsafe-inline'; img-src 'self' blob:; connect-src 'self'; form-action 'self'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n",body.len());
    let _=stream.write_all(body);
}
fn page(photos:&[Photo], base:&str, nonce:&str, message:&str)->String{
    let mut gallery=String::new();
    if !message.is_empty(){gallery.push_str(&format!("<p role=\"status\">{}</p>",escape(message)))}
    for p in photos{
        gallery.push_str(&format!("<div class=\"photo\"><img src=\"{base}/thumb/{id}\" alt=\"{name}\"><form method=\"post\" action=\"{base}/manage\"><input type=\"hidden\" name=\"id\" value=\"{id}\"><label>Wallpaper name<input name=\"name\" maxlength=\"48\" value=\"{name}\"></label><div class=\"actions\"><button name=\"action\" value=\"apply\">Apply</button><button class=\"minor\" name=\"action\" value=\"rename\">Rename</button><button class=\"delete\" name=\"action\" value=\"delete\">Delete</button></div></form></div>",id=p.id,name=escape(&p.name)));
    }
    if photos.is_empty(){gallery.push_str("<p>No custom wallpapers yet.</p>")}
    include_str!("custom_wallpaper.html").replace("%%COUNT%%",&format!("{}/{}",photos.len(),MAX_PHOTOS)).replace("%%BASE%%",base).replace("%%NONCE%%",nonce).replace("%%GALLERY%%",&gallery)
}
enum Update {Ready(String), Changed(Vec<Photo>,Option<String>), Error(String), Closed}
fn serve(dir:PathBuf,tx:mpsc::Sender<Update>,cancel:Arc<AtomicBool>)->Result<(),String>{
    fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;fs::set_permissions(&dir,fs::Permissions::from_mode(0o700)).map_err(|e|e.to_string())?;}
    let ip=phone_link::lan_ip().ok_or("No local network address")?;
    if !ip.parse::<std::net::Ipv4Addr>().is_ok_and(|ip|ip.is_private()){return Err("Connect the TV to a private LAN first".into())}
    let (listener,port)=phone_link::bind_listener(&ip)?;
    let nonce=phone_link::random_hex();
    let base=format!("/wallpaper/{}",phone_link::random_hex());
    let _=tx.send(Update::Ready(format!("http://{ip}:{port}{base}")));
    let begin=Instant::now();
    while !cancel.load(Ordering::Relaxed)&&begin.elapsed()<Duration::from_secs(300){
        let (mut stream,_)=match listener.accept(){
            Ok(s)=>s,Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>{thread::sleep(Duration::from_millis(75));continue},Err(e)=>return Err(e.to_string())
        };
        let Ok(r)=request(&mut stream,&base) else {response(&mut stream,"400 Bad Request","text/plain",b"Invalid request",&nonce);continue};
        if cancel.load(Ordering::Relaxed)||begin.elapsed()>=Duration::from_secs(300){break}
        let (path,query)=r.path.split_once('?').unwrap_or((&r.path,""));
        let mut photos=load(&dir);
        let mut message=String::new();
        if r.method=="GET"&&path==base{
            let html=page(&photos,&base,&nonce,"");response(&mut stream,"200 OK","text/html; charset=utf-8",html.as_bytes(),&nonce);continue
        }
        if r.method=="GET" && let Some(id)=path.strip_prefix(&format!("{base}/thumb/")) && valid_id(id) && photos.iter().any(|p|p.id==id) {
            if let Ok(bytes)=fs::read(file(&dir,id,"-thumb.jpg")){response(&mut stream,"200 OK","image/jpeg",&bytes,&nonce);continue}
        }
        if r.method=="POST"&&path==format!("{base}/upload")&&r.content_type=="image/jpeg"{
            let form=phone_link::parse_form(query);
            match store(&dir,form.get("name").map(String::as_str).unwrap_or(""),&r.body){
                Ok(p)=>{let _=tx.send(Update::Changed(load(&dir),Some(p.id)));response(&mut stream,"200 OK","text/plain",b"Photo applied",&nonce);}
                Err(e)=>response(&mut stream,"400 Bad Request","text/plain",e.as_bytes(),&nonce)
            }
            continue
        }
        if r.method=="POST"&&path==format!("{base}/manage")&&r.body.len()<=4096&&r.content_type.starts_with("application/x-www-form-urlencoded") {
            let form=phone_link::parse_form(std::str::from_utf8(&r.body).unwrap_or(""));
            let id=form.get("id").map(String::as_str).unwrap_or("");
            let mut select=None;
            if valid_id(id)&&let Some(p)=photos.iter_mut().find(|p|p.id==id){
                match form.get("action").map(String::as_str){
                    Some("rename")=>{p.name=name_clean(form.get("name").map(String::as_str).unwrap_or(""));message=write_meta(&dir,p).err().unwrap_or("Renamed".into());}
                    Some("delete")=>{match fs::remove_file(file(&dir,id,".json")){Ok(())=>{for ext in [".jpg","-thumb.jpg"]{let _=fs::remove_file(file(&dir,id,ext));}message="Deleted".into()},Err(e)=>message=e.to_string()}}
                    Some("apply")=>{select=Some(id.to_owned());message="Photo applied".into()}
                    _=>message="Invalid action".into()
                }
                photos=load(&dir);let _=tx.send(Update::Changed(photos.clone(),select));
            }
            let html=page(&photos,&base,&nonce,&message);response(&mut stream,"200 OK","text/html; charset=utf-8",html.as_bytes(),&nonce);continue
        }
        response(&mut stream,"404 Not Found","text/plain",b"Link unavailable",&nonce)
    }
    Ok(())
}
#[derive(Default)]
pub struct Ui {
    pub dir:PathBuf,
    pub photos:Vec<Photo>,
    pub qr:Vec<Vec<bool>>,
    pub status:String,
    receiver:Option<mpsc::Receiver<Update>>,
    cancel:Option<Arc<AtomicBool>>,
}
impl Ui {
    pub fn init(&mut self,prefs:&Path){self.dir=prefs.with_file_name("custom-wallpapers");self.photos=load(&self.dir);}
    pub fn path(&self,id:&str,thumb:bool)->Option<String>{
        if !valid_id(id)||!self.photos.iter().any(|p|p.id==id){return None}
        Some(file(&self.dir,id,if thumb{"-thumb.jpg"}else{".jpg"}).to_string_lossy().into_owned())
    }
    pub fn cancel_session(&mut self){if let Some(c)=&self.cancel{c.store(true,Ordering::Relaxed)} self.qr.clear();}
    pub fn stop(&mut self){if let Some(c)=self.cancel.take(){c.store(true,Ordering::Relaxed)}self.receiver=None;self.qr.clear();}
    pub fn start(&mut self){
        if self.receiver.is_some(){self.status="Previous session closing — reopen in a moment".into();return} self.photos=load(&self.dir);self.status="Starting local upload…".into();
        let dir=self.dir.clone();let cancel=Arc::new(AtomicBool::new(false));let flag=cancel.clone();
        let (tx,rx)=mpsc::channel();
        self.receiver=Some(rx);self.cancel=Some(cancel);
        thread::spawn(move||{if let Err(e)=serve(dir,tx.clone(),flag){let _=tx.send(Update::Error(e));}let _=tx.send(Update::Closed);});
    }
}
impl Drop for Ui {fn drop(&mut self){self.stop();}}
pub fn tick(s:&mut State,prefs:&Path){
    if (s.page!=Page::Settings||s.settings_level!=SettingsLevel::WallpaperUpload)&&s.custom_wallpapers.receiver.is_some(){
        s.custom_wallpapers.cancel_session();
    }
    while let Some(update)=s.custom_wallpapers.receiver.as_ref().and_then(|r|r.try_recv().ok()){
        s.dirty=true;
        match update{
            Update::Ready(url)=>{if s.custom_wallpapers.cancel.as_ref().is_some_and(|c|c.load(Ordering::Relaxed)){continue} s.custom_wallpapers.qr=phone_link::qr_matrix(&url);s.custom_wallpapers.status="Scan to upload or manage photos".into();}
            Update::Changed(photos,select)=>{
                s.custom_wallpapers.photos=photos;
                if let Some(id)=select{s.preferences.background=id.clone();s.photo_background_backup=id;s.previous_background=None;s.wallpaper_gallery_video=false;}
                if valid_id(&s.preferences.background)&&s.custom_wallpapers.path(&s.preferences.background,false).is_none(){s.preferences.background="dunes".into();s.previous_background=None;}
                if valid_id(&s.photo_background_backup)&&s.custom_wallpapers.path(&s.photo_background_backup,false).is_none(){s.photo_background_backup="dunes".into()}
                s.custom_wallpapers.status=match crate::storage::save(prefs,&s.preferences){Ok(())=>"Gallery updated".into(),Err(e)=>format!("Could not save preference: {e}")};
            }
            Update::Error(e)=>{s.custom_wallpapers.status=e;}
            Update::Closed=>{s.custom_wallpapers.stop();if s.custom_wallpapers.status=="Scan to upload or manage photos"||s.custom_wallpapers.status=="Gallery updated"{s.custom_wallpapers.status="Link expired — reopen to start again".into();}}
        }
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn gallery_storage_roundtrip(){
        let dir=std::env::temp_dir().join(format!("luma-test-{}",phone_link::random_hex()));
        fs::create_dir(&dir).unwrap();
        let mut b=Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut b).encode_image(&image::DynamicImage::new_rgb8(W,H)).unwrap();
        let mut p=store(&dir,"  Reef  ",&b).unwrap();
        assert_eq!(load(&dir)[0].name,"Reef");
        assert!(valid_id(&p.id));
        assert_eq!(image::image_dimensions(file(&dir,&p.id,".jpg")).unwrap(),(W,H));
        assert_eq!(image::image_dimensions(file(&dir,&p.id,"-thumb.jpg")).unwrap(),(408,230));
        p.name="Renamed <reef>".into();write_meta(&dir,&p).unwrap();
        assert!(page(&load(&dir),"/test","nonce","").contains("Renamed &lt;reef&gt;"));
        fs::remove_file(file(&dir,&p.id,".json")).unwrap();
        assert!(load(&dir).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test] fn safe_ids_and_decode_limits(){assert!(valid_id(&format!("custom-{}","a".repeat(64))));assert!(!valid_id("../dunes"));assert!(!valid_id("custom-abc"));assert!(decode(b"not JPEG").is_err());let mut b=Vec::new();image::codecs::jpeg::JpegEncoder::new(&mut b).encode_image(&image::DynamicImage::new_rgb8(32,32)).unwrap();assert!(decode(&b).is_err());}
}
