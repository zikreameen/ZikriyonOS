//! Shared minimal ZDS client for independently launched first-party apps.
//! All drawing is submitted through authenticated ZDS IPC; apps never touch fb0.
use core::arch::asm;

const SYS_READ: usize = 0;
const SYS_WRITE: usize = 1;
const SYS_CLOSE: usize = 3;
const SYS_SOCKET: usize = 41;
const SYS_CONNECT: usize = 42;
const SYS_NANOSLEEP: usize = 35;
const SYS_EXIT_GROUP: usize = 231;
const SYS_OPENAT: usize = 257;
const SYS_GETDENTS64: usize = 217;
const AT_FDCWD: isize = -100;
const AF_UNIX: usize = 1;
const SOCK_STREAM: usize = 1;
const HEADER: usize = 20;
const MAX_FRAME: usize = 256;
const MAX_CHUNK: usize = 228;
const W: usize = 480;
const H: usize = 320;
const SURFACE_CREATE: u16 = 2;
const SURFACE_DESTROY: u16 = 4;
const FOCUS_REQUEST: u16 = 5;
const EVENT_READ: u16 = 6;
const SURFACE_PIXELS: u16 = 7;

#[repr(C)]
struct SockAddrUn { family: u16, path: [u8; 108] }
#[repr(C)]
struct Timespec { seconds: i64, nanoseconds: i64 }

#[inline(always)]
unsafe fn syscall3(n: usize, a: usize, b: usize, c: usize) -> isize {
    let r: isize;
    asm!("syscall", inlateout("rax") n as isize => r, in("rdi") a, in("rsi") b, in("rdx") c,
        lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}
#[inline(always)]
unsafe fn syscall4(n: usize, a: usize, b: usize, c: usize, d: usize) -> isize {
    let r: isize;
    asm!("syscall", inlateout("rax") n as isize => r, in("rdi") a, in("rsi") b, in("rdx") c,
        in("r10") d, lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}
unsafe fn write_all(fd: isize, data: &[u8]) -> bool {
    let mut at = 0;
    while at < data.len() {
        let n = syscall3(SYS_WRITE, fd as usize, data[at..].as_ptr() as usize, data.len()-at);
        if n <= 0 { return false; }
        at += n as usize;
    }
    true
}
unsafe fn read_exact(fd: isize, data: &mut [u8]) -> bool {
    let mut at = 0;
    while at < data.len() {
        let n = syscall3(SYS_READ, fd as usize, data[at..].as_mut_ptr() as usize, data.len()-at);
        if n <= 0 { return false; }
        at += n as usize;
    }
    true
}
fn put16(b: &mut [u8], at: usize, v: u16) { b[at..at+2].copy_from_slice(&v.to_le_bytes()); }
fn put32(b: &mut [u8], at: usize, v: u32) { b[at..at+4].copy_from_slice(&v.to_le_bytes()); }
fn get16(b: &[u8], at: usize) -> u16 { u16::from_le_bytes([b[at],b[at+1]]) }
fn get32(b: &[u8], at: usize) -> u32 { u32::from_le_bytes([b[at],b[at+1],b[at+2],b[at+3]]) }

unsafe fn send(fd: isize, opcode: u16, id: u32, payload: &[u8]) -> bool {
    let len = HEADER + payload.len();
    if len > MAX_FRAME { return false; }
    let mut frame = [0u8; MAX_FRAME];
    frame[..4].copy_from_slice(b"ZDS1"); put16(&mut frame,4,1); put16(&mut frame,6,opcode);
    put32(&mut frame,8,len as u32); put32(&mut frame,12,id);
    frame[HEADER..len].copy_from_slice(payload);
    write_all(fd,&frame[..len])
}
unsafe fn response(fd: isize, frame: &mut [u8;MAX_FRAME]) -> usize {
    if !read_exact(fd,&mut frame[..HEADER]) { return 0; }
    let len=get32(frame,8) as usize;
    if len < HEADER+2 || len > MAX_FRAME || !read_exact(fd,&mut frame[HEADER..len]) { return 0; }
    len
}
unsafe fn ok(fd: isize, id: u32, frame: &mut [u8;MAX_FRAME]) -> bool {
    let n=response(fd,frame);
    n==22 && &frame[..4]==b"ZDS1" && get16(frame,4)==1 && get16(frame,6)==0x8000
        && get32(frame,8)==22 && get32(frame,12)==id && get32(frame,16)==0
        && get16(frame,HEADER)==0
}
unsafe fn sleep_ms(ms:u64) {
    let t=Timespec{seconds:(ms/1000) as i64,nanoseconds:((ms%1000)*1_000_000) as i64};
    let _=syscall3(SYS_NANOSLEEP,&t as *const Timespec as usize,0,0);
}
fn pixel(buf:&mut [u8],x:usize,y:usize,c:[u8;4]) {
    if x<W && y<H { let i=(y*W+x)*4; buf[i..i+4].copy_from_slice(&c); }
}
fn rect(buf:&mut [u8],x:usize,y:usize,w:usize,h:usize,c:[u8;4]) {
    let y1=(y+h).min(H); let x1=(x+w).min(W);
    for yy in y.min(H)..y1 { for xx in x.min(W)..x1 { pixel(buf,xx,yy,c); } }
}
fn glyph(c:u8)->[u8;7] {
    match c {
        b'A'=>[14,17,17,31,17,17,17], b'B'=>[30,17,17,30,17,17,30],
        b'C'=>[14,17,16,16,16,17,14], b'D'=>[30,17,17,17,17,17,30],
        b'E'=>[31,16,16,30,16,16,31], b'F'=>[31,16,16,30,16,16,16],
        b'G'=>[14,17,16,23,17,17,15], b'H'=>[17,17,17,31,17,17,17],
        b'I'=>[14,4,4,4,4,4,14], b'J'=>[7,2,2,2,18,18,12],
        b'K'=>[17,18,20,24,20,18,17], b'L'=>[16,16,16,16,16,16,31],
        b'M'=>[17,27,21,21,17,17,17], b'N'=>[17,25,25,21,19,19,17],
        b'O'=>[14,17,17,17,17,17,14], b'P'=>[30,17,17,30,16,16,16],
        b'Q'=>[14,17,17,17,21,18,13], b'R'=>[30,17,17,30,20,18,17],
        b'S'=>[15,16,16,14,1,1,30], b'T'=>[31,4,4,4,4,4,4],
        b'U'=>[17,17,17,17,17,17,14], b'V'=>[17,17,17,17,17,10,4],
        b'W'=>[17,17,17,21,21,21,10], b'X'=>[17,17,10,4,10,17,17],
        b'Y'=>[17,17,10,4,4,4,4], b'Z'=>[31,1,2,4,8,16,31],
        b'0'=>[14,17,19,21,25,17,14], b'1'=>[4,12,4,4,4,4,14],
        b'2'=>[14,17,1,2,4,8,31], b'3'=>[30,1,1,14,1,1,30],
        b'4'=>[2,6,10,18,31,2,2], b'5'=>[31,16,16,30,1,1,30],
        b'6'=>[14,16,16,30,17,17,14], b'7'=>[31,1,2,4,8,8,8],
        b'8'=>[14,17,17,14,17,17,14], b'9'=>[14,17,17,15,1,1,14],
        b':'=>[0,4,4,0,4,4,0], b'.'=>[0,0,0,0,0,12,12],
        b'/'=>[1,2,2,4,8,8,16], b'-'=>[0,0,0,31,0,0,0],
        b' '=>[0;7], _=>[31,17,1,2,4,0,4],
    }
}
fn text(buf:&mut [u8],mut x:usize,y:usize,s:&str,scale:usize,c:[u8;4]) {
    for ch in s.bytes() {
        let g=glyph(ch.to_ascii_uppercase());
        for (row,bits) in g.iter().enumerate() {
            for col in 0..5 { if bits & (1 << (4-col)) != 0 { rect(buf,x+col*scale,y+row*scale,scale,scale,c); } }
        }
        x+=6*scale;
        if x>=W { break; }
    }
}
fn paint(
    buf:&mut [u8], settings:bool, entries:&[u8], kinds:&[u8;6], selected:usize,
    path:&str, directory_ok:bool, preview:&[u8], preview_name:&str
) {
    rect(buf,0,0,W,H,[245,249,253,255]);
    rect(buf,0,0,W,38,[226,238,250,255]);
    rect(buf,0,0,5,H,if settings {[150,82,210,255]} else {[42,105,220,255]});
    text(buf,18,13,if settings {"SETTINGS"} else {"ZIKRIYON FILES"},2,[24,43,70,255]);
    rect(buf,430,10,28,20,[252,230,230,255]);
    text(buf,438,16,"X",1,[160,35,35,255]);
    text(buf,20,58,if settings {"SYSTEM PREFERENCES"} else {"LOCATION"},1,[52,76,108,255]);
    if !settings { text(buf,112,58,path,1,[35,66,112,255]); }
    rect(buf,18,76,444,1,[205,218,232,255]);
    if settings {
        let labels=["DISPLAY","PAPER GLASS THEME","RESOLUTION","INPUT","KEYBOARD AND POINTER","ABOUT","ZIKRIYONOS 32"];
        for (i,label) in labels.iter().enumerate() {
            let y=94+i*31;
            rect(buf,22,y,436,25,[255,255,255,255]);
            text(buf,34,y+9,label,1,[45,64,88,255]);
            if i==1 { rect(buf,414,y+7,28,12,[54,116,224,255]); }
        }
    } else if !preview.is_empty() {
        rect(buf,22,88,436,24,[232,241,250,255]);
        text(buf,32,97,preview_name,1,[45,64,88,255]);
        let mut at=0usize; let mut row=0usize;
        while at<preview.len() && row<10 {
            let mut end=at; while end<preview.len() && preview[end]!=b'\n' { end+=1; }
            let line=&preview[at..end];
            if let Ok(s)=core::str::from_utf8(line) {
                rect(buf,22,116+row*16,436,15,[255,255,255,255]);
                text(buf,30,120+row*16,s,1,[45,64,88,255]);
            }
            at=end+1; row+=1;
        }
    } else {
        rect(buf,22,88,436,24,[232,241,250,255]);
        text(buf,32,97,"NAME",1,[60,85,115,255]);
        text(buf,365,97,"TYPE",1,[60,85,115,255]);
        if !directory_ok {
            text(buf,34,132,"FOLDER COULD NOT BE READ",1,[180,55,55,255]);
        } else if entries.is_empty() {
            text(buf,34,132,"THIS FOLDER IS EMPTY",1,[110,128,150,255]);
        } else {
            let mut at=0usize; let mut row=0usize;
            while at<entries.len() && row<6 {
                let mut end=at; while end<entries.len() && entries[end]!=0 { end+=1; }
                if end>at {
                    let y=116+row*27;
                    rect(buf,22,y,436,24,if row==selected {[218,233,252,255]} else {[255,255,255,255]});
                    if let Ok(name)=core::str::from_utf8(&entries[at..end]) { text(buf,32,y+9,name,1,[45,64,88,255]); }
                    text(buf,365,y+9,if kinds[row]==4 {"FOLDER"} else {"FILE"},1,[110,128,150,255]);
                    row+=1;
                }
                at=end+1;
            }
        }
    }
    rect(buf,18,286,444,1,[205,218,232,255]);
    text(buf,20,300,if settings {"ESC TO CLOSE"} else {"UP DOWN SELECT  ENTER OPEN  BACKSPACE UP"},1,[90,110,135,255]);
}
unsafe fn load_directory(path:&[u8],out:&mut [u8],kinds:&mut [u8;6])->(usize,usize,bool) {
    let fd=syscall4(SYS_OPENAT,AT_FDCWD as usize,path.as_ptr() as usize,0o200000,0);
    if fd<0 { return (0,0,false); }
    let mut raw=[0u8;4096];
    let n=syscall3(SYS_GETDENTS64,fd as usize,raw.as_mut_ptr() as usize,raw.len());
    let _=syscall3(SYS_CLOSE,fd as usize,0,0);
    if n<0 { return (0,0,false); }
    let mut off=0usize; let mut used=0usize; let mut count=0usize;
    while off+19<n as usize && count<6 {
        let reclen=u16::from_le_bytes([raw[off+16],raw[off+17]]) as usize;
        if reclen<20 || off+reclen>n as usize { break; }
        let mut end=off+19; while end<off+reclen && raw[end]!=0 { end+=1; }
        let name=&raw[off+19..end];
        if name!=b"." && name!=b".." && !name.is_empty() && used+name.len()+1<out.len() {
            out[used..used+name.len()].copy_from_slice(name); used+=name.len(); out[used]=0; used+=1;
            kinds[count]=raw[off+18]; count+=1;
        }
        off+=reclen;
    }
    (used,count,true)
}
unsafe fn read_preview(path:&[u8],out:&mut [u8])->usize {
    let fd=syscall4(SYS_OPENAT,AT_FDCWD as usize,path.as_ptr() as usize,0,0);
    if fd<0 { return 0; }
    let n=syscall3(SYS_READ,fd as usize,out.as_mut_ptr() as usize,out.len());
    let _=syscall3(SYS_CLOSE,fd as usize,0,0);
    if n>0 { n as usize } else { 0 }
}
unsafe fn submit_pixels(fd:isize,handle:u32,id:&mut u32,pixels:&[u8],frame:&mut [u8;MAX_FRAME])->bool {
    let mut offset=0usize;
    while offset<pixels.len() {
        let chunk=(pixels.len()-offset).min(MAX_CHUNK);
        let mut payload=[0u8;8+MAX_CHUNK]; put32(&mut payload,0,handle); put32(&mut payload,4,offset as u32);
        payload[8..8+chunk].copy_from_slice(&pixels[offset..offset+chunk]);
        if !send(fd,SURFACE_PIXELS,*id,&payload[..8+chunk]) || !ok(fd,*id,frame) { return false; }
        offset+=chunk; *id+=1;
    }
    true
}
unsafe fn destroy(fd:isize,handle:u32,id:&mut u32,frame:&mut [u8;MAX_FRAME]) {
    let mut p=[0u8;4]; put32(&mut p,0,handle);
    if send(fd,SURFACE_DESTROY,*id,&p) { let _=ok(fd,*id,frame); }
    *id+=1; let _=syscall3(SYS_CLOSE,fd as usize,0,0);
}
#[derive(Clone, Copy)]
pub enum AppKind { Files, Settings }
pub fn run(kind:AppKind)->! {
    unsafe {
        let fd=syscall3(SYS_SOCKET,AF_UNIX,SOCK_STREAM,0);
        if fd<0 { exit(10); }
        let mut addr=SockAddrUn{family:AF_UNIX as u16,path:[0;108]};
        let path=b"/tmp/zikriyon-zds.sock\0"; addr.path[..path.len()].copy_from_slice(path);
        if syscall3(SYS_CONNECT,fd as usize,&addr as *const _ as usize,(2+path.len()))<0 { exit(11); }
        let mut frame=[0u8;MAX_FRAME]; let mut id=1u32;
        if !send(fd,1,id,&[]) || !ok(fd,id,&mut frame) { exit(12); } id+=1;
        let x=((1280-W)/2) as u32; let y=((800-H)/2) as u32;
        let mut create=[0u8;20]; put32(&mut create,0,x); put32(&mut create,4,y);
        put32(&mut create,8,W as u32); put32(&mut create,12,H as u32); create[16]=0; create[17]=1;
        if !send(fd,SURFACE_CREATE,id,&create) { exit(13); }
        let n=response(fd,&mut frame);
        if n!=26 || get16(&frame,6)!=0x8000 || get32(&frame,12)!=id || get16(&frame,HEADER)!=0 { exit(14); }
        let handle=get32(&frame,22); if handle==0 { exit(15); } id+=1;
        let mut entries=[0u8;512];
        let mut entry_kinds=[0u8;6];
        let mut entry_len=0usize;
        let mut entry_count=0usize;
        let mut directory_ok=true;
        let mut current_path=[0u8;192];
        let mut current_len=0usize;
        let mut preview=[0u8;2048];
        let mut preview_len=0usize;
        let mut preview_name=[0u8;128];
        let mut preview_name_len=0usize;
        let mut selected=0usize;
        if matches!(kind,AppKind::Files) {
            current_path[..5].copy_from_slice(b"/home");
            current_len=5; current_path[current_len]=0;
            let loaded=load_directory(&current_path[..=current_len],&mut entries,&mut entry_kinds);
            entry_len=loaded.0; entry_count=loaded.1; directory_ok=loaded.2;
        }
        let mut pixels=[0u8;W*H*4];
        let path_label=core::str::from_utf8(&current_path[..current_len]).unwrap_or("/home");
        paint(&mut pixels,matches!(kind,AppKind::Settings),&entries[..entry_len],&entry_kinds,selected,path_label,directory_ok,&preview[..preview_len],core::str::from_utf8(&preview_name[..preview_name_len]).unwrap_or(""));
        if !submit_pixels(fd,handle,&mut id,&pixels,&mut frame) { destroy(fd,handle,&mut id,&mut frame); exit(16); }
        let mut p=[0u8;4]; put32(&mut p,0,handle);
        if !send(fd,FOCUS_REQUEST,id,&p) || !ok(fd,id,&mut frame) { destroy(fd,handle,&mut id,&mut frame); exit(17); } id+=1;
        loop {
            let limit=8u16.to_le_bytes();
            if !send(fd,EVENT_READ,id,&limit) { destroy(fd,handle,&mut id,&mut frame); exit(18); }
            let n=response(fd,&mut frame);
            if n>=24 && get16(&frame,6)==0x8000 && get32(&frame,12)==id {
                let count=get16(&frame,22) as usize;
                if n==24+count*24 {
                    for i in 0..count {
                        let at=24+i*24; let event_kind=frame[at]; let code=get16(&frame,at+2);
                        let value=get32(&frame,at+4) as i32;
                        if event_kind==7 && value==1 && matches!(kind,AppKind::Files) {
                            let mut changed=false;
                            match code {
                                1 => { destroy(fd,handle,&mut id,&mut frame); exit(0); }
                                103 => { if entry_count>0 { selected=selected.saturating_sub(1); changed=true; } }
                                108 => { if entry_count>0 { selected=(selected+1).min(entry_count-1); changed=true; } }
                                14 => {
                                    if preview_len>0 { preview_len=0; preview_name_len=0; changed=true; }
                                    else if current_len>5 {
                                        let mut slash=current_len;
                                        while slash>1 && current_path[slash-1]!=b'/' { slash-=1; }
                                        current_len=if slash>1 { slash-1 } else { 1 };
                                        current_path[current_len]=0; selected=0;
                                        let loaded=load_directory(&current_path[..=current_len],&mut entries,&mut entry_kinds);
                                        entry_len=loaded.0; entry_count=loaded.1; directory_ok=loaded.2; changed=true;
                                    }
                                }
                                28 => {
                                    if preview_len>0 { preview_len=0; preview_name_len=0; changed=true; }
                                    else if selected<entry_count {
                                        let mut at=0usize; let mut row=0usize;
                                        while row<selected && at<entry_len { while at<entry_len && entries[at]!=0 { at+=1; } at+=1; row+=1; }
                                        let mut end=at; while end<entry_len && entries[end]!=0 { end+=1; }
                                        if end>at {
                                            let name=&entries[at..end];
                                            if entry_kinds[selected]==4 && current_len+name.len()+2<current_path.len() {
                                                if current_len>1 { current_path[current_len]=b'/'; current_len+=1; }
                                                current_path[current_len..current_len+name.len()].copy_from_slice(name);
                                                current_len+=name.len(); current_path[current_len]=0; selected=0;
                                                let loaded=load_directory(&current_path[..=current_len],&mut entries,&mut entry_kinds);
                                                entry_len=loaded.0; entry_count=loaded.1; directory_ok=loaded.2; changed=true;
                                            } else if entry_kinds[selected]!=4 {
                                                let mut full=[0u8;320]; full[..current_len].copy_from_slice(&current_path[..current_len]);
                                                let mut plen=current_len;
                                                if plen>1 { full[plen]=b'/'; plen+=1; }
                                                full[plen..plen+name.len()].copy_from_slice(name); plen+=name.len(); full[plen]=0;
                                                preview_len=read_preview(&full[..=plen],&mut preview);
                                                preview_name_len=name.len().min(preview_name.len());
                                                preview_name[..preview_name_len].copy_from_slice(&name[..preview_name_len]);
                                                changed=true;
                                            }
                                        }
                                    }
                                }
                                _=>{}
                            }
                            if changed {
                                let label=core::str::from_utf8(&current_path[..current_len]).unwrap_or("/home");
                                paint(&mut pixels,false,&entries[..entry_len],&entry_kinds,selected,label,directory_ok,&preview[..preview_len],core::str::from_utf8(&preview_name[..preview_name_len]).unwrap_or(""));
                                if !submit_pixels(fd,handle,&mut id,&pixels,&mut frame) { destroy(fd,handle,&mut id,&mut frame); exit(20); }
                            }
                        } else if event_kind==7 && code==1 && value==1 {
                            destroy(fd,handle,&mut id,&mut frame); exit(0);
                        }
                        if event_kind==9 && code==272 && value==1 {
                            let ex=get32(&frame,at+8) as i32; let ey=get32(&frame,at+12) as i32;
                            if matches!(kind,AppKind::Files) && ex>=422 && ex<858 && ey>=356 && ey<518 {
                                let row=((ey-356)/27) as usize;
                                if row<entry_count && row!=selected {
                                    selected=row;
                                    let label=core::str::from_utf8(&current_path[..current_len]).unwrap_or("/home");
                                    paint(&mut pixels,false,&entries[..entry_len],&entry_kinds,selected,label,directory_ok,&preview[..preview_len],core::str::from_utf8(&preview_name[..preview_name_len]).unwrap_or(""));
                                    if !submit_pixels(fd,handle,&mut id,&pixels,&mut frame) { destroy(fd,handle,&mut id,&mut frame); exit(21); }
                                }
                            }
                            if ex>=830 && ex<860 && ey>=250 && ey<272 {
                                destroy(fd,handle,&mut id,&mut frame); exit(0);
                            }
                        }
                    }
                }
            } else { destroy(fd,handle,&mut id,&mut frame); exit(19); }
            id+=1; sleep_ms(40);
        }
    }
}
fn exit(code:i32)->! { unsafe { let _=syscall3(SYS_EXIT_GROUP,code as usize,0,0); loop { asm!("ud2",options(noreturn)); } } }
#[no_mangle] pub unsafe extern "C" fn memset(dst:*mut u8,v:i32,n:usize)->*mut u8 { for i in 0..n { core::ptr::write_volatile(dst.add(i),v as u8); } dst }
#[no_mangle] pub unsafe extern "C" fn memcpy(dst:*mut u8,src:*const u8,n:usize)->*mut u8 { for i in 0..n { core::ptr::write_volatile(dst.add(i),core::ptr::read_volatile(src.add(i))); } dst }
core::arch::global_asm!(".section .text.start, \"ax\"",".globl _start","_start:","xor ebp, ebp","and rsp, -16","call app_main","ud2");
