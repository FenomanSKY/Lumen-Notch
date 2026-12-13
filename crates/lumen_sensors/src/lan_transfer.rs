// [Diubah oleh Gemini - 2026-12-09] Server LAN Transfer File HP <-> PC (Rust TcpListener port 8731-8740, token acak /u/<token>, CSP ketat, 0 auto-exec)

use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_UPLOAD_BYTES: usize = 256 * 1024 * 1024;

pub struct LanTransferServer {
    pub url: String,
    stop: Arc<AtomicBool>,
    received: Arc<Mutex<Vec<PathBuf>>>,
    join: Option<JoinHandle<()>>,
}

impl LanTransferServer {
    /// Memulai server LAN HTTP pada port `8731..=8740` dengan token acak & folder unduhan aman.
    pub fn start() -> Result<Self, String> {
        let mut listener = None;
        let mut bound_port = 8731u16;
        for port in 8731u16..=8740u16 {
            if let Ok(l) = TcpListener::bind(("0.0.0.0", port)) {
                bound_port = port;
                listener = Some(l);
                break;
            }
        }
        let listener = listener.ok_or("Port LAN 8731-8740 sedang dipakai")?;
        let _ = listener.set_nonblocking(true);

        let ip = detect_local_lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());
        let token = generate_session_token();
        let base_path = format!("/u/{token}");
        let url = format!("http://{ip}:{bound_port}{base_path}");

        let stop = Arc::new(AtomicBool::new(false));
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop_bg = Arc::clone(&stop);
        let recv_bg = Arc::clone(&received);

        let save_dir = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Downloads")
            .join("Lumen-Transfer");
        let _ = fs::create_dir_all(&save_dir);

        let join = thread::Builder::new()
            .name("notch-lan-transfer".to_string())
            .spawn(move || {
                while !stop_bg.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = handle_client(stream, &base_path, &save_dir, &recv_bg);
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(80));
                        }
                        Err(_) => break,
                    }
                }
            })
            .ok();

        Ok(Self {
            url,
            stop,
            received,
            join,
        })
    }

    pub fn take_received_files(&self) -> Vec<PathBuf> {
        self.received
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }
}

impl Drop for LanTransferServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn detect_local_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.168.1.1:80").ok()?;
    let addr = sock.local_addr().ok()?;
    Some(addr.ip().to_string())
}

fn generate_session_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    let mix = (nanos as u64) ^ ((std::process::id() as u64) << 24) ^ 0xA5A5_5A5A_1234_5678;
    format!("{:08x}", (mix ^ (mix >> 32)) as u32)
}

fn sanitize_filename(raw: &str) -> String {
    let decoded = lumen_core::guard::percent_decode_lossy(raw);
    let clean: String = decoded
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .take(96)
        .collect();
    let trimmed = clean.trim().trim_matches('.');
    if trimmed.is_empty() {
        "file_hp.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn handle_client(
    mut stream: TcpStream,
    base_path: &str,
    save_dir: &Path,
    received: &Arc<Mutex<Vec<PathBuf>>>,
) -> std::io::Result<()> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut header_buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1024];
    let mut header_end = None;
    while header_buf.len() < 16_384 {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        header_buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = header_buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = Some(pos + 4);
            break;
        }
    }
    let Some(h_end) = header_end else {
        return Ok(());
    };
    let head_str = String::from_utf8_lossy(&header_buf[..h_end]);
    let mut lines = head_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");

    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0);
            }
        }
    }

    if !target.starts_with(base_path) {
        return write_http(&mut stream, "403 Forbidden", "text/plain", b"Sesi tidak valid");
    }

    let sub = &target[base_path.len()..];
    if method == "GET" && (sub.is_empty() || sub == "/") {
        let html = build_upload_page_html(base_path);
        return write_http(&mut stream, "200 OK", "text/html; charset=utf-8", html.as_bytes());
    }

    if method == "POST" && sub.starts_with("/f") {
        if content_len == 0 || content_len > MAX_UPLOAD_BYTES {
            return write_http(&mut stream, "413 Payload Too Large", "text/plain", b"Ukuran file di luar batas");
        }
        let raw_name = sub
            .split("n=")
            .nth(1)
            .unwrap_or("upload.bin")
            .split('&')
            .next()
            .unwrap_or("upload.bin");
        let safe_name = sanitize_filename(raw_name);
        let out_path = save_dir.join(&safe_name);
        let mut f = File::create(&out_path)?;
        let already = &header_buf[h_end..];
        let take_init = already.len().min(content_len);
        f.write_all(&already[..take_init])?;
        let mut remaining = content_len - take_init;
        let mut chunk = [0u8; 16_384];
        while remaining > 0 {
            let to_read = chunk.len().min(remaining);
            let n = stream.read(&mut chunk[..to_read])?;
            if n == 0 {
                break;
            }
            f.write_all(&chunk[..n])?;
            remaining -= n;
        }
        f.sync_all()?;
        if let Ok(mut g) = received.lock() {
            g.push(out_path);
        }
        return write_http(
            &mut stream,
            "200 OK",
            "text/plain; charset=utf-8",
            b"Terkirim ke Rak File Lumen Notch (tidak dieksekusi otomatis)",
        );
    }

    write_http(&mut stream, "404 Not Found", "text/plain", b"Not Found")
}

fn write_http(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(hdr.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn build_upload_page_html(base_path: &str) -> String {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Lumen Notch Transfer</title>
<style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#08090d;color:#f4f6fa;font-family:system-ui,sans-serif}}
.card{{width:min(92vw,380px);padding:24px;border-radius:22px;background:#14161e;border:1px solid rgba(255,255,255,.1)}}
h1{{margin:0 0 8px;font-size:18px}}p{{margin:0 0 18px;color:#9ba3b4;font-size:13px}}
input,button{{width:100%;padding:12px;border-radius:12px;border:0;font-size:14px;box-sizing:border-box}}
input{{background:#1e222d;color:#fff;margin-bottom:12px}}button{{background:#0a84ff;color:#fff;font-weight:600;cursor:pointer}}
#st{{margin-top:12px;font-size:13px;color:#30d158}}</style></head>
<body><div class="card"><h1>Lumen Notch LAN Transfer</h1><p>Kirim berkas dari HP langsung ke Rak File PC (100% jaringan lokal Wi-Fi).</p>
<input id="f" type="file"><button id="b">Kirim ke PC</button><div id="st"></div></div>
<script>document.getElementById('b').onclick=async()=>{{const f=document.getElementById('f').files[0];if(!f)return;
document.getElementById('st').textContent='Mengirim '+f.name+'...';
const r=await fetch('{base_path}/f?n='+encodeURIComponent(f.name),{{method:'POST',body:f}});
document.getElementById('st').textContent=await r.text();}};</script></body></html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_uploaded_filenames_against_traversal() {
        assert_eq!(sanitize_filename("../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_filename("foto%20liburan.jpg"), "foto liburan.jpg");
    }
}
