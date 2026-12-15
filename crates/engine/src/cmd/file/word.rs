use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};
use wait_timeout::ChildExt;
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

pub fn engine_dir() -> Option<PathBuf> {
    let root = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    };
    root.is_absolute().then(|| root.join("FigNoHelp/Office-26.8.3"))
}
pub fn engine_binary() -> &'static str {
    if cfg!(windows) { "program/soffice.com" } else { "Contents/MacOS/soffice" }
}
pub fn needs_setup() -> bool {
    !crate::automation::file_access::automated() && crate::automation::file_access::current().is_none() && office().is_err()
}
fn office() -> Fallible<PathBuf> {
    let mut candidates = vec![PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice")];
    if let Some(root) = engine_dir() {
        candidates.push(root.join(engine_binary()));
    }
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(key) {
            candidates.push(PathBuf::from(root).join("LibreOffice/program/soffice.com"));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates
            .extend(std::env::split_paths(&path).filter(|p| p.is_absolute()).map(|p| p.join(if cfg!(windows) { "soffice.com" } else { "soffice" })));
    }
    candidates.into_iter().find(|p| p.is_file()).ok_or_else(|| "请先安装 LibreOffice / Install LibreOffice first".into())
}
fn a4(xml: &str) -> Fallible<String> {
    let layout = regex::Regex::new(r"<style:page-layout-properties\b[^>]*>")?;
    let sizes = regex::Regex::new(r#"\s+(fo:page-(width|height)|style:print-orientation)="[^"]*""#)?;
    if !layout.is_match(xml) {
        return Err("未找到纸张设置".into());
    }
    Ok(layout
        .replace_all(xml, |c: &regex::Captures<'_>| {
            sizes.replace_all(&c[0], "").replacen(
                "<style:page-layout-properties",
                r#"<style:page-layout-properties fo:page-width="21cm" fo:page-height="29.7cm" style:print-orientation="portrait""#,
                1,
            )
        })
        .into_owned())
}
pub(super) fn convert(bytes: &[u8], ext: &str) -> Fallible<Vec<u8>> {
    let bin = office()?;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    // Headless LibreOffice may only see its bundled Latin fonts. Give the isolated
    // profile our trusted built-in CJK fallback before either conversion pass.
    if let Some(face) = figcraft_text::fontdb::find_face("Noto Sans CJK SC", "Regular")
        && let figcraft_text::fontdb::FontBytes::Static(data) = &face.bytes
    {
        let fonts = dir.join("profile/user/fonts");
        fs::create_dir_all(&fonts)?;
        fs::write(fonts.join("NotoSansCJKsc-Regular.otf"), data)?;
    }
    let profile = url::Url::from_directory_path(dir.join("profile")).map_err(|_| "临时目录不可用")?;
    let run = |input: &str, format: &str| -> Fallible<()> {
        let mut cmd = Command::new(&bin);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .current_dir(dir)
            .arg(format!("-env:UserInstallation={profile}"))
            .args(["--headless", "--norestore", "--convert-to", format, "--outdir", ".", input])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        match child.wait_timeout(Duration::from_secs(90))? {
            Some(status) if status.success() => Ok(()),
            Some(_) => Err("LibreOffice 转换失败".into()),
            None => {
                let _ = child.kill();
                let _ = child.wait();
                Err("转换超时".into())
            }
        }
    };
    let name = format!("source.{ext}");
    fs::write(dir.join(&name), bytes)?;
    run(&name, "fodt")?;
    let input = dir.join("source.fodt");
    let mut xml = String::new();
    fs::File::open(input).map_err(|_| "请检查文档是否损坏或加密")?.take(256 * 1024 * 1024 + 1).read_to_string(&mut xml)?;
    if xml.len() > 256 * 1024 * 1024 {
        return Err("文档过大".into());
    }
    fs::File::create(dir.join("layout.fodt"))?.write_all(a4(&xml)?.as_bytes())?;
    run("layout.fodt", "pdf:writer_pdf_Export")?;
    Ok(fs::read(dir.join("layout.pdf"))?)
}
#[test]
fn all_sections_reflow() -> Fallible<()> {
    let xml = r#"<style:page-layout-properties fo:page-width="9in" style:print-orientation="landscape" fo:margin="1cm"/>"#.repeat(2);
    let out = a4(&xml)?;
    assert_eq!(out.matches("29.7cm").count(), 2);
    assert!(!out.contains("landscape") && out.contains("1cm") && !out.contains("9in"));
    Ok(())
}
