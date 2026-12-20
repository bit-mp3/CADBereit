//! Optional local adapter. Only the operator can enable it at process start.
//! The .NET helper receives streams only. It also reads DWG into an in-memory
//! DXF when explicitly enabled. No paths are passed to the subprocess.
use cadbereit_engine::{Error, Result, err, model::Model, project::DwgAdapter};
use std::{
    env,
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Adapter {
    host: PathBuf,
    dll: PathBuf,
}
fn unavailable() -> Box<Error> {
    Error::new(
        "DWG_BACKEND_UNAVAILABLE",
        "Нужны dotnet 8+ и локальная сборка dwg/CADBereitDwg.dll. Доступен DXF.",
    )
}
fn io_error(e: std::io::Error) -> Box<Error> {
    Error::new("DWG_CONVERSION", e.to_string())
}

impl Adapter {
    /// Verify the actual runtime and encoder, not just file presence.
    pub fn probe() -> Result<Self> {
        let adapter = Self::locate()?;
        let _budget = cadbereit_engine::budget::Guard::request();
        let demo = cadbereit_engine::project::Project::empty().eval(crate::setup::ROOM)?;
        demo.dwg(Some(&adapter))?;
        Ok(adapter)
    }
    pub fn locate() -> Result<Self> {
        let exe = env::current_exe().map_err(|_| unavailable())?;
        let dir = exe.parent().ok_or_else(unavailable)?.join("dwg");
        #[cfg(windows)]
        let host = env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .or_else(|| {
                env::var("SystemDrive")
                    .ok()
                    .map(|drive| PathBuf::from(format!(r"{drive}\Program Files")))
            })
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
            .join("dotnet")
            .join("dotnet.exe");
        #[cfg(not(windows))]
        let host = PathBuf::from("/usr/bin/dotnet");
        let dll = dir.join("CADBereitDwg.dll");
        if !host.is_absolute()
            || !host.is_file()
            || !dll.is_file()
            || !dir.join("ACadSharp.dll").is_file()
            || !dir.join("CADBereitDwg.runtimeconfig.json").is_file()
        {
            return Err(unavailable());
        }
        Ok(Self { host, dll })
    }
}
impl Adapter {
    pub fn decode(&self, raw: &[u8]) -> Result<String> {
        if raw.len() < 64 || !raw.starts_with(b"AC10") {
            return err("DWG_FORMAT", "Не найден заголовок DWG AC10xx");
        }
        let bytes = self.process(raw, Some("--decode"))?;
        if bytes.len() > 4 * 1024 * 1024 {
            return err("LIMIT", "Преобразованный DXF больше 4 МиБ");
        }
        String::from_utf8(bytes).map_err(|_| Error::new("DWG_CONVERSION", "Нужен DXF UTF-8"))
    }
    pub fn inspect(&self, raw: &[u8]) -> Result<(String, String)> {
        if raw.len() < 64 || !raw.starts_with(b"AC10") {
            return err("DWG_FORMAT", "No DWG header");
        }
        let bytes = self.process(raw, Some("--inspect"))?;
        if !(33..=32 + 16 * 1024 * 1024).contains(&bytes.len()) {
            return err("DWG_CONVERSION", "Invalid inspection response");
        }
        let (digest, data) = bytes.split_at(32);
        let hash = digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let text = std::str::from_utf8(data)
            .map_err(|_| Error::new("DWG_CONVERSION", "Expected UTF-8 DXF"))?;
        Ok((text.to_owned(), hash))
    }
    fn process(&self, dxf: &[u8], decode: Option<&str>) -> Result<Vec<u8>> {
        if dxf.len() > 32 * 1024 * 1024 {
            return err("LIMIT", "Файл для адаптера больше 32 МиБ");
        }
        let mut command = Command::new(&self.host);
        command
            .arg(&self.dll)
            .current_dir(self.dll.parent().unwrap())
            .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .env("DOTNET_NOLOGO", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(flag) = decode {
            command.arg(flag).env("DOTNET_GCHeapHardLimit", "10000000");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|_| unavailable())?;
        let mut input = child.stdin.take().unwrap();
        let out = child.stdout.take().unwrap();
        let diag = child.stderr.take().unwrap();
        let mut data = vec![];

        thread::scope(|scope| -> Result<()> {
            let write = scope.spawn(move || input.write_all(dxf));
            let read = scope.spawn(|| out.take(33_554_433).read_to_end(&mut data));
            let diagnostic = scope.spawn(move || -> std::io::Result<Vec<u8>> {
                let mut msg = vec![];
                diag.take(8192).read_to_end(&mut msg)?;
                Ok(msg)
            });
            let t = Instant::now();
            let status = loop {
                if let Some(result) = child.try_wait().map_err(io_error)? {
                    break result;
                }
                if t.elapsed() > Duration::from_secs(20) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return err("TIMEOUT", "Превышено время конвертации DWG");
                }
                thread::sleep(Duration::from_millis(8));
            };
            let write_result = write.join().unwrap();
            read.join().unwrap().map_err(io_error)?;
            let message = diagnostic.join().unwrap().map_err(io_error)?;
            if !status.success() {
                let detail = String::from_utf8_lossy(&message);
                if detail.contains("install or update .NET")
                    || detail.contains("framework was not found")
                {
                    return Err(unavailable());
                }
                return err(
                    "DWG_CONVERSION",
                    format!(
                        "Конвертация или проверка DWG не пройдена. {}",
                        detail
                            .lines()
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(240)
                            .collect::<String>()
                    ),
                );
            }
            write_result.map_err(io_error)?;
            Ok(())
        })?;
        Ok(data)
    }
}

impl DwgAdapter for Adapter {
    fn convert(&self, dxf: &[u8]) -> Result<Vec<u8>> {
        self.process(dxf, None)
    }

    fn verify(&self, bytes: &[u8], _source: &Model) -> Result<()> {
        // The helper has already verified layers, layouts, block ownership,
        // placement, attributes, text and dimensions against the source DXF.
        if !(512..=33_554_432).contains(&bytes.len())
            || !bytes.starts_with(b"AC1032")
            || bytes[128..236] != bytes[bytes.len() - 108..]
        {
            return err("DWG_VERIFICATION", "Повреждён ответ адаптера DWG");
        }
        Ok(())
    }
}
