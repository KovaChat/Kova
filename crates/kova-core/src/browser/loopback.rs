use std::net::Ipv4Addr;

use kova_platform::time::timeout;
use matrix_sdk::reqwest::Url;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::{LOGIN_TIMEOUT, TOO_LONG, belongs_to};
use crate::Error;

const REQUEST_LIMIT: usize = 8192;
const ANSWER_OK: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<!doctype html><title>Kova</title><body style=\"background:#000;color:#dcdcdc;font-family:monospace;padding:2em\">You can close this tab and go back to Kova.";
const ANSWER_MISSING: &str = "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n";

pub(super) struct Return {
    listener: TcpListener,
    port: u16,
}

impl Return {
    pub fn registered() -> String {
        "http://127.0.0.1/".into()
    }

    pub async fn prepare() -> Result<Self, Error> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(Error::Storage)?;
        let port = listener.local_addr().map_err(Error::Storage)?.port();
        Ok(Self { listener, port })
    }

    pub fn redirect(&self) -> Url {
        Url::parse(&format!("http://{}:{}/", Ipv4Addr::LOCALHOST, self.port))
            .expect("redirect is a url")
    }

    pub fn wait(self, state: &str) -> impl Future<Output = Result<Url, Error>> + use<> {
        let state = state.to_owned();
        async move {
            timeout(LOGIN_TIMEOUT, self.wait_for_redirect(&state))
                .await
                .map_err(|_| TOO_LONG)?
                .map_err(Error::Storage)
        }
    }

    async fn wait_for_redirect(&self, state: &str) -> std::io::Result<Url> {
        loop {
            let (mut stream, _) = self.listener.accept().await?;
            let mut buffer = vec![0u8; REQUEST_LIMIT];
            let read = stream.read(&mut buffer).await?;
            let url = request_target(&buffer[..read])
                .and_then(|target| self.redirect().join(target).ok())
                .filter(|url| belongs_to(url, state));
            let answer = if url.is_some() {
                ANSWER_OK
            } else {
                ANSWER_MISSING
            };
            let _ = stream.write_all(answer.as_bytes()).await;
            let _ = stream.shutdown().await;
            if let Some(url) = url {
                return Ok(url);
            }
        }
    }
}

fn request_target(request: &[u8]) -> Option<&str> {
    let line = request.split(|byte| *byte == b'\r').next()?;
    let line = std::str::from_utf8(line).ok()?;
    let mut parts = line.split(' ');
    (parts.next()? == "GET").then_some(())?;
    parts.next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_target_is_read_from_the_request_line() {
        let request = b"GET /?code=abc&state=xyz HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert_eq!(request_target(request), Some("/?code=abc&state=xyz"));
        assert_eq!(request_target(b"POST / HTTP/1.1\r\n"), None);
    }
}
