//! Serveur HTTP minimal pour les tests (réponses figées par préfixe de chemin).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub struct Route {
    pub prefix: &'static str,
    pub status: u16,
    pub body: Vec<u8>,
}

pub struct TestServer {
    pub base: String,
    pub requests: Arc<Mutex<Vec<String>>>,
}

pub fn serve(routes: Vec<Route>) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let reqs = requests.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            if reader.read_line(&mut first).is_err() {
                continue;
            }
            let mut headers = vec![first.trim().to_string()];
            loop {
                let mut l = String::new();
                if reader.read_line(&mut l).unwrap_or(0) == 0 || l == "\r\n" {
                    break;
                }
                headers.push(l.trim().to_string());
            }
            let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
            reqs.lock().unwrap().push(headers.join("\n"));
            let route = routes.iter().find(|r| path.starts_with(r.prefix));
            let (status, body) = route
                .map(|r| (r.status, r.body.clone()))
                .unwrap_or((404, b"{}".to_vec()));
            let mut s = stream;
            let _ = write!(
                s,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(&body);
        }
    });
    TestServer { base, requests }
}
