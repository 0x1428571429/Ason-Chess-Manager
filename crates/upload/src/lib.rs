//! Puts a sealed event file into S3-compatible storage (Cloudflare R2 and
//! others), signed with AWS Signature Version 4. Knows nothing about
//! tournaments, so it can be used by any program.

use std::{
    io::Read,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig};

/// What phones and the CDN may keep a copy for: results are live.
pub const CACHE: &str = "public, max-age=5";
pub const CONTENT_TYPE: &str = "application/octet-stream";

/// Where to put the files, and the password for it. Never printed.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    /// `https://<account>.r2.cloudflarestorage.com`, with no path.
    endpoint: String,
    bucket: String,
    /// `auto` for R2.
    region: String,
    access_key_id: String,
    secret_access_key: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Nobody answered; try again later.
    Unreachable,
    /// The password is wrong or may not write there.
    Refused,
    /// Any other answer.
    Status(u16),
}

impl Target {
    /// `None` if the settings cannot be used. Without TLS only this computer
    /// itself is accepted, for testing.
    pub fn parse(json: &[u8]) -> Option<Self> {
        let mut t: Target = serde_json::from_slice(json).ok()?;
        t.endpoint = t.endpoint.trim_end_matches('/').to_owned();
        let (scheme, host) = t.endpoint.split_once("://")?;
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        let safe = scheme == "https" || (scheme == "http" && (name == "127.0.0.1" || name == "localhost"));
        let plain = |s: &str, extra: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
        (safe
            && plain(host, ".-:")
            && plain(&t.bucket, ".-")
            && plain(&t.region, "-")
            && plain(&t.access_key_id, "")
            && !t.secret_access_key.is_empty())
        .then_some(t)
    }

    /// Writes `file` under `key`, over whatever is there.
    pub fn put(&self, key: &str, file: &[u8]) -> Result<(), Error> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let date = date(now);
        let path = format!("/{}/{key}", self.bucket);
        let (scheme, host) = self.endpoint.split_once("://").ok_or(Error::Unreachable)?;
        let host = host.strip_suffix(if scheme == "https" { ":443" } else { ":80" }).unwrap_or(host);
        let hash = hex(&Sha256::digest(file));
        let headers = [("host", host), ("x-amz-content-sha256", hash.as_str()), ("x-amz-date", date.as_str())];
        let authorization = authorization("PUT", &path, &headers, &hash, &self.region, &self.access_key_id, &self.secret_access_key);

        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            // A redirect would hand the signed request to someone else.
            .max_redirects(0)
            .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
            .build()
            .into();
        let reply = agent
            .put(format!("{scheme}://{host}{path}"))
            .header("x-amz-content-sha256", &hash)
            .header("x-amz-date", &date)
            .header("authorization", authorization)
            .header("content-type", CONTENT_TYPE)
            .header("cache-control", CACHE)
            .send(file)
            .map_err(|_| Error::Unreachable)?;
        let status = reply.status().as_u16();
        let _ = reply.into_body().into_reader().take(64 * 1024).read_to_end(&mut Vec::new());
        match status {
            200..=299 => Ok(()),
            401 | 403 => Err(Error::Refused),
            other => Err(Error::Status(other)),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(key: &[u8], data: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("any length will do");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// `headers` are in alphabetical order, among them `x-amz-date`.
fn authorization(method: &str, path: &str, headers: &[(&str, &str)], hash: &str, region: &str, id: &str, secret: &str) -> String {
    let date = headers.iter().find(|(name, _)| *name == "x-amz-date").map_or("", |(_, value)| value);
    let day = date.get(..8).unwrap_or("");
    let names = headers.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(";");
    let lines: String = headers.iter().map(|(name, value)| format!("{name}:{value}\n")).collect();
    let request = format!("{method}\n{path}\n\n{lines}\n{names}\n{hash}");
    let scope = format!("{day}/{region}/s3/aws4_request");
    let text = format!("AWS4-HMAC-SHA256\n{date}\n{scope}\n{}", hex(&Sha256::digest(request)));
    let key = [region, "s3", "aws4_request"].iter().fold(mac(format!("AWS4{secret}").as_bytes(), day), |key, part| mac(&key, part));
    format!("AWS4-HMAC-SHA256 Credential={id}/{scope}, SignedHeaders={names}, Signature={}", hex(&mac(&key, &text)))
}

/// `20261224T071732Z`
fn date(seconds: u64) -> String {
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Days since 1 March of the year 0, in cycles of 400 years.
    let z = days + 719_468;
    let (era, day) = (z / 146_097, z % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let (d, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = era * 400 + year + u64::from(month <= 2);
    format!("{year:04}{month:02}{d:02}T{:02}{:02}{:02}Z", time / 3600, time / 60 % 60, time % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        net::{TcpListener, TcpStream},
        thread,
    };

    /// Answers one request with `reply` and gives back what was asked.
    fn server(reply: &'static str) -> (String, thread::JoinHandle<(String, Vec<u8>)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = thread::spawn(move || {
            let mut stream: TcpStream = listener.accept().unwrap().0;
            let (mut got, mut chunk) = (Vec::new(), [0; 4096]);
            loop {
                if let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&got[..end]).to_ascii_lowercase();
                    let length: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                    if got.len() >= end + 4 + length {
                        write!(stream, "HTTP/1.1 {reply}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                        return (head, got.split_off(end + 4));
                    }
                }
                let read = stream.read(&mut chunk).unwrap();
                assert_ne!(read, 0, "request cut short");
                got.extend_from_slice(&chunk[..read]);
            }
        });
        (url, asked)
    }

    fn target(endpoint: &str) -> Option<Target> {
        Target::parse(format!(r#"{{"endpoint":"{endpoint}","bucket":"events","region":"auto","accessKeyId":"EXAMPLEID","secretAccessKey":"examplesecret"}}"#).as_bytes())
    }

    /// The expected value was made by `curl --aws-sigv4`, not by this code.
    #[test]
    fn signs_as_curl_does() {
        let hash = hex(&Sha256::digest(b"ASEV test"));
        let headers = [("host", "example.invalid"), ("x-amz-content-sha256", hash.as_str()), ("x-amz-date", "20261224T071732Z")];
        assert_eq!(
            authorization("PUT", "/events/v1/events/abcdefghjkmnpqrs", &headers, &hash, "auto", "EXAMPLEID", "examplesecret"),
            "AWS4-HMAC-SHA256 Credential=EXAMPLEID/20261224/auto/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, \
             Signature=9c88f73551ee1d2f7eb9f99fbfc9ca35c8acf22935ac5fe181f26648371cc318"
        );
    }

    #[test]
    fn writes_the_file_byte_for_byte_with_a_short_cache_time() {
        let (url, asked) = server("200 OK");
        let file: Vec<u8> = (0..=255).cycle().take(200_000).collect();
        target(&url).unwrap().put("v1/events/abc", &file).unwrap();
        let (head, body) = asked.join().unwrap();
        assert_eq!(body, file);
        assert!(head.starts_with("put /events/v1/events/abc http/1.1"), "{head}");
        for line in ["cache-control: public, max-age=5", "content-type: application/octet-stream", "credential=exampleid/"] {
            assert!(head.contains(line), "{line} missing: {head}");
        }
        assert!(!head.contains("examplesecret"));
    }

    #[test]
    fn says_why_it_was_not_written() {
        for (reply, error) in [("403 Forbidden", Error::Refused), ("503 Busy", Error::Status(503)), ("302 Found\r\nLocation: http://127.0.0.1:1/", Error::Status(302))] {
            let (url, asked) = server(reply);
            assert_eq!(target(&url).unwrap().put("k", b"x"), Err(error));
            asked.join().unwrap();
        }
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert_eq!(target(&format!("http://{free}")).unwrap().put("k", b"x"), Err(Error::Unreachable));
    }

    #[test]
    fn refuses_settings_that_would_send_the_password_in_the_open() {
        assert!(target("https://abc.r2.cloudflarestorage.com").is_some());
        for bad in ["http://example.com", "http://127.0.0.1.example.com", "https://a.example/path", "https://user@a.example", "ftp://a.example", "a.example"] {
            assert!(target(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn writes_the_date_as_the_signature_wants_it() {
        assert_eq!(date(0), "19700101T000000Z");
        assert_eq!(date(1_798_096_652), "20261224T071732Z");
    }
}
