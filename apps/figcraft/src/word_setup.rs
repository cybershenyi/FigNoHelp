//! Only intercept Word drops in an interactive desktop session. Neither the file
//! nor its name is sent with the download. Pin the official release by SHA-256.
use figcraft_engine::cmd::file::word::{engine_binary, engine_dir, needs_setup};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
#[cfg(windows)]
const PACKAGE: (&str, u64, &str) =
    ("win/x86_64/LibreOffice_26.8.3_Win_x86-64.msi", 376311808, "0e6918c273eabbdbbd800ee0dacbbf130a14c13c2e4cec861b06dd59e015bf94");
#[cfg(target_os = "macos")]
const PACKAGE: (&str, u64, &str) =
    ("mac/aarch64/LibreOffice_26.8.3_MacOS_aarch64.dmg", 300731117, "66524a2350123ab7dfd48c76be86f3e8e371fb2e2acb606cd0e734e9aa455454");

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(Default)]
struct Job {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}
#[derive(Clone, Default)]
struct Pending {
    files: Vec<egui::DroppedFileHandle>,
    job: Option<Arc<Job>>,
    error: Option<String>,
}
fn run(cmd: &mut Command) -> ResultOf<()> {
    if !cmd.status()?.success() {
        return Err("组件安装失败，请检查磁盘空间或手动安装 LibreOffice".into());
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn unpack(input: &Path, out: &Path) -> ResultOf<()> {
    let mount = out.with_file_name("mounted");
    run(Command::new("/usr/bin/hdiutil").args(["attach", "-readonly", "-nobrowse", "-mountpoint"]).arg(&mount).arg(input))?;
    let copy = run(Command::new("/usr/bin/ditto").arg(mount.join("LibreOffice.app")).arg(out));
    run(Command::new("/usr/bin/hdiutil").arg("detach").arg(&mount))?;
    copy?;
    run(Command::new("/usr/bin/codesign").args(["--verify", "--strict"]).arg(out))
}
#[cfg(windows)]
fn unpack(input: &Path, out: &Path) -> ResultOf<()> {
    let mut target = std::ffi::OsString::from("TARGETDIR=");
    target.push(out);
    let windows = std::env::var_os("SystemRoot").ok_or("找不到 Windows 目录")?;
    run(Command::new(Path::new(&windows).join("System32/msiexec.exe")).arg("/a").arg(input).args(["/qn", "/norestart"]).arg(target))
}
fn install(job: &Job) -> ResultOf<()> {
    let target = engine_dir().ok_or("找不到用户目录")?;
    let root = target.parent().ok_or("找不到安装目录")?;
    fs::create_dir_all(root)?;
    let tmp = tempfile::tempdir_in(root)?;
    let input = tmp.path().join(if cfg!(windows) { "office.msi" } else { "office.dmg" });
    let mut file = fs::File::create(&input)?;
    let agent: ureq::Agent = ureq::Agent::config_builder().https_only(true).timeout_global(Some(Duration::from_secs(1800))).build().into();
    let url = format!("https://download.documentfoundation.org/libreoffice/stable/26.8.3/{}", PACKAGE.0);
    let mut response = agent.get(&url).call()?;
    let mut stream = response.body_mut().as_reader().take(PACKAGE.1 + 1);
    let mut buf = vec![0; 131072];
    let mut hash = Sha256::new();
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        job.bytes.fetch_add(n as u64, Ordering::Relaxed);
    }
    file.sync_all()?;
    drop(file);
    if job.bytes.load(Ordering::Relaxed) != PACKAGE.1 || format!("{:x}", hash.finalize()) != PACKAGE.2 {
        return Err("安装包校验未通过，已停止安装".into());
    }
    let out = tmp.path().join("engine");
    unpack(&input, &out)?;
    if !out.join(engine_binary()).is_file() {
        return Err("未找到排版引擎，请手动安装 LibreOffice".into());
    }
    fs::rename(&out, target)?;
    Ok(())
}
pub fn show(ctx: &egui::Context) {
    if cfg!(all(target_os = "macos", not(target_arch = "aarch64"))) {
        return;
    }
    let id = egui::Id::unique("word_setup");
    let mut state = ctx.data_mut(|d| d.remove_temp::<Pending>(id)).unwrap_or_default();
    if ctx.input(|i| i.raw.dropped_files.iter().any(|f| word(f.path()))) && needs_setup() {
        ctx.input_mut(|i| {
            i.raw.dropped_files.retain(|f| {
                if word(f.path()) {
                    state.files.push(f.clone());
                    false
                } else {
                    true
                }
            })
        });
    }
    if state.files.is_empty() {
        return;
    }
    if let Some(job) = &state.job {
        let result = job.result.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(done) = result {
            state.job = None;
            match done {
                Ok(()) => {
                    ctx.input_mut(|i| i.raw.dropped_files.append(&mut state.files));
                    return;
                }
                Err(e) => state.error = Some(e),
            }
        }
    }
    egui::Modal::new(id).show(ctx, |ui| {
        ui.set_width(350.);
        ui.heading("Word 排版引擎");
        let mb = PACKAGE.1 as f64 / 1e6;
        if let Some(job) = &state.job {
            let n = job.bytes.load(Ordering::Relaxed);
            ui.label(if n >= PACKAGE.1 { "正在校验并安装…" } else { "正在下载 LibreOffice…" });
            ui.add(egui::ProgressBar::new(n as f32 / PACKAGE.1 as f32).show_percentage());
            ui.label(format!("{:.1} / {mb:.1} MB", n as f64 / 1e6));
            ctx.request_repaint_after(Duration::from_millis(150));
        } else {
            ui.label(format!("导入 Word 需要下载排版引擎，是否下载？\nLibreOffice · {mb:.1} MB，安装后可离线使用。文档只在本机处理。"));
            if let Some(error) = &state.error {
                ui.label(error);
            }
            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    state.files.clear()
                }
                if ui.button(if state.error.is_some() { "重试" } else { "下载" }).clicked() {
                    let job = Arc::new(Job::default());
                    state.job = Some(job.clone());
                    std::thread::spawn(move || {
                        let r = install(&job).map_err(|e| e.to_string());
                        *job.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                    });
                }
            });
        }
    });
    if !state.files.is_empty() {
        ctx.data_mut(|d| d.insert_temp(id, state));
    }
}
fn word(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("doc") || s.eq_ignore_ascii_case("docx"))
}
