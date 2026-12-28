//! Convert native Word documents into a cached PDF without modifying the source.
use std::{fs, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};
use sha2::{Digest, Sha256};

fn cache_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("No application folder")?.join("reader-data").join("word-cache");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
fn valid_pdf(p: &Path) -> bool {
    let Ok(mut f) = fs::File::open(p) else { return false; };
    let mut head = [0_u8; 5];
    f.read_exact(&mut head).is_ok() && &head == b"%PDF-"
}
fn key(p: &Path) -> Result<String, String> {
    let mut f=fs::File::open(p).map_err(|e| e.to_string())?;
    let mut hash=Sha256::new();
    hash.update(b"klein-reader-word-v1");
    hash.update(p.extension().unwrap_or_default().to_string_lossy().as_bytes());
    let mut buffer=vec![0_u8; 65536];
    loop {
        let n=f.read(&mut buffer).map_err(|e|e.to_string())?;
        if n==0 { break; }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}",hash.finalize()))
}
pub fn prepare(path: &Path) -> Result<PathBuf, String> {
    let ext=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext=="pdf" {return Ok(path.to_owned())}
    if ext!="doc" && ext!="docx" {return Err("Supported formats: PDF, DOC, DOCX".into())}
    #[cfg(not(windows))]
    return Err("Word conversion requires Windows and Microsoft Word.".into());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let input=path.canonicalize().map_err(|e|e.to_string())?;
        let input = PathBuf::from(input.to_string_lossy().strip_prefix(r"\\?\").unwrap_or(&input.to_string_lossy()).to_owned());
        let dir=cache_dir()?;
        let id=key(&input)?;
        let out=dir.join(format!("{id}.pdf"));
        if valid_pdf(&out) {return Ok(out)}
        let temp=dir.join(format!("{id}-{}.part.pdf", std::process::id()));
        let script_text=include_str!("word_convert.ps1");
        let logpath=dir.join(format!("{id}-{}.log",std::process::id()));
        let log=fs::File::create(&logpath).map_err(|e|e.to_string())?;
        let err=log.try_clone().map_err(|e|e.to_string())?;
        let powershell=std::env::var_os("SystemRoot").map(PathBuf::from).ok_or("SystemRoot is not set")?.join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        let mut child=Command::new(powershell)
            .args(["-NoProfile","-NonInteractive","-Command"])
            .arg(format!("& {{ {script_text} }} -InputPath $env:KLEIN_WORD_INPUT -OutputPath $env:KLEIN_WORD_OUTPUT"))
            .env("KLEIN_WORD_INPUT", &input).env("KLEIN_WORD_OUTPUT", &temp)
            .stdin(Stdio::null()).stdout(Stdio::from(log)).stderr(Stdio::from(err))
            .creation_flags(0x08000000).spawn().map_err(|e|format!("Word conversion could not start: {e}"))?;
        let start=Instant::now();
        let result=loop{
            match child.try_wait().map_err(|e|e.to_string())? {
                Some(status)=>break status,
                None if start.elapsed()>Duration::from_secs(120)=>{
                    let _=child.kill(); let _=child.wait();
                    return Err("Word conversion timed out. Check for a Word dialog.".into());
                },
                None=>std::thread::sleep(Duration::from_millis(100)),
            }
        };
        if !result.success() || !valid_pdf(&temp){
            let msg=fs::read_to_string(&logpath).unwrap_or_default();
            return Err(format!("Could not convert Word document. {}",msg.chars().take(500).collect::<String>()));
        }
        if !valid_pdf(&out) {
            fs::rename(&temp,&out).map_err(|e|e.to_string())?;
        } else { let _=fs::remove_file(&temp); }
        let _=fs::remove_file(&logpath);
        Ok(out)
    }
}
