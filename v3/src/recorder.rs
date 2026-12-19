use crate::models::{PacketEvent, RecordingStatus, SavedRecording};
use chrono::Utc;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

pub struct PacketRecorder {
    dir: PathBuf,
    writer: Option<BufWriter<File>>,
    filename: String,
    format: String,
    count: u64,
}

impl PacketRecorder {
    pub fn new() -> Self {
        let dir = std::env::var_os("NETVISION_REC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("recordings")
            });
        let _ = fs::create_dir_all(&dir);
        give_back_to_user(&dir);
        Self {
            dir,
            writer: None,
            filename: String::new(),
            format: "json".to_string(),
            count: 0,
        }
    }

    pub fn start(&mut self, format: &str) -> Result<RecordingStatus, String> {
        self.stop();
        let _ = fs::create_dir_all(&self.dir);
        let fmt = if format == "csv" { "csv" } else { "json" };
        let ts = Utc::now().format("%Y-%m-%dT%H-%M-%S").to_string();
        let filename = format!("capture_{}.{}", ts, fmt);
        let path = self.dir.join(&filename);

        let file = File::create(&path).map_err(|e| format!("Failed to create recording: {}", e))?;
        give_back_to_user(&path);
        let mut writer = BufWriter::new(file);
        if fmt == "csv" {
            let _ = writeln!(
                writer,
                "timestamp,length,srcIp,srcPort,dstIp,dstPort,protocol,app,domain,direction,clientIp,info"
            );
        } else {
            let _ = writeln!(writer, "[");
        }

        self.writer = Some(writer);
        self.filename = filename;
        self.format = fmt.to_string();
        self.count = 0;

        Ok(self.status())
    }

    pub fn write_packet(&mut self, pkt: &PacketEvent) {
        let Some(ref mut w) = self.writer else {
            return;
        };
        self.count += 1;

        if self.format == "csv" {
            let safe_app = pkt.app.name.replace(',', ";").replace('"', "\"\"");
            let safe_dom = pkt.domain.replace(',', ";").replace('"', "\"\"");
            let safe_info = pkt.info.replace(',', ";").replace('"', "\"\"");
            let _ = writeln!(
                w,
                "{},{},{},{},{},{},{},\"{}\",\"{}\",{},{},\"{}\"",
                pkt.timestamp_ms,
                pkt.length,
                pkt.src_ip,
                pkt.src_port.map(|p| p.to_string()).unwrap_or_default(),
                pkt.dst_ip,
                pkt.dst_port.map(|p| p.to_string()).unwrap_or_default(),
                pkt.protocol,
                safe_app,
                safe_dom,
                pkt.direction,
                pkt.client_ip.clone().unwrap_or_default(),
                safe_info
            );
        } else if let Ok(json) = serde_json::to_string(pkt) {
            if self.count > 1 {
                let _ = writeln!(w, ",");
            }
            let _ = write!(w, "{}", json);
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut w) = self.writer.take() {
            if self.format == "json" {
                let _ = writeln!(w, "\n]");
            }
            let _ = w.flush();
        }
    }

    pub fn status(&self) -> RecordingStatus {
        RecordingStatus {
            active: self.writer.is_some(),
            filename: self.filename.clone(),
            format: self.format.clone(),
            count: self.count,
        }
    }

    pub fn list_saved(&self) -> Vec<SavedRecording> {
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.ends_with(".json") || name.ends_with(".csv") {
                        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        out.push(SavedRecording {
                            name: name.to_string(),
                            path,
                            size_bytes,
                        });
                    }
                }
            }
        }
        out.sort_by(|a, b| b.name.cmp(&a.name));
        out
    }

    #[allow(dead_code)]
    pub fn delete_saved(&self, name: &str) {
        let safe = PathBuf::from(name);
        if let Some(file_name) = safe.file_name() {
            let target = self.dir.join(file_name);
            let _ = fs::remove_file(target);
        }
    }

    #[allow(dead_code)]
    pub fn recordings_dir(&self) -> &PathBuf {
        &self.dir
    }
}

impl Drop for PacketRecorder {
    fn drop(&mut self) {
        self.stop();
    }
}

/// When launched through pkexec (root), hand created files back to the real user.
#[cfg(unix)]
fn give_back_to_user(path: &std::path::Path) {
    use std::os::unix::ffi::OsStrExt;
    if let Some((uid, gid)) = crate::elevate::original_owner() {
        if let Ok(c_path) = std::ffi::CString::new(path.as_os_str().as_bytes()) {
            unsafe {
                libc::chown(c_path.as_ptr(), uid, gid);
            }
        }
    }
}

#[cfg(not(unix))]
fn give_back_to_user(_path: &std::path::Path) {}
