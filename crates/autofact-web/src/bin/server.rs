//! Servidor HTTP concurrente en `std` puro para servir la vista previa WebAssembly de Autofact.
//!
//! Sin dependencias externas: escucha en `0.0.0.0:8080` (o `PORT`), atiende cada conexión en
//! su propio hilo con timeout de lectura (evitando bloqueos por sockets especulativos de
//! Chrome/Safari móvil) y sirve `index.html` y `autofact_web.wasm` sin restricciones de iframe/CORS.

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use std::env;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    fn handle_client(mut stream: TcpStream, static_dir: &Path) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

        let mut req_buf = [0u8; 4096];
        let n = match stream.read(&mut req_buf) {
            Ok(n) if n > 0 => n,
            _ => return,
        };
        let req = String::from_utf8_lossy(&req_buf[..n]);
        let first_line = req.lines().next().unwrap_or("");
        let mut parts = first_line.split_whitespace();
        let method = parts.next().unwrap_or("GET");
        let raw_path = parts.next().unwrap_or("/");
        let clean_path = raw_path.split('?').next().unwrap_or("/");

        if method == "OPTIONS" {
            let resp = b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, OPTIONS\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp);
            return;
        }

        let (file_name, content_type) = match clean_path {
            "/" | "/index.html" => ("index.html", "text/html; charset=utf-8"),
            "/autofact_web.wasm" => ("autofact_web.wasm", "application/wasm"),
            "/favicon.ico" => {
                let empty = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(empty);
                return;
            }
            _ => {
                let not_found = b"HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found";
                let _ = stream.write_all(not_found);
                return;
            }
        };

        let full_path = static_dir.join(file_name);
        match fs::read(&full_path) {
            Ok(body) => {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store, no-cache, must-revalidate\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
                    content_type,
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                if method != "HEAD" {
                    let _ = stream.write_all(&body);
                }
                let _ = stream.flush();
            }
            Err(e) => {
                let msg = format!("Archivo no encontrado ({}): {:?}", file_name, e);
                let header = format!(
                    "HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    msg.len()
                );
                let _ = stream.write_all(header.as_bytes());
                if method != "HEAD" {
                    let _ = stream.write_all(msg.as_bytes());
                }
            }
        }
    }

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let static_dir = Arc::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static"));

    let listener = TcpListener::bind(&addr)
        .unwrap_or_else(|e| panic!("No se pudo abrir el servidor en {}: {:?}", addr, e));
    println!(
        "Autofact Web Preview escuchando en http://{} (dir: {})",
        addr,
        static_dir.display()
    );

    for stream in listener.incoming() {
        if let Ok(stream) = stream {
            let dir = Arc::clone(&static_dir);
            thread::spawn(move || handle_client(stream, &dir));
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
