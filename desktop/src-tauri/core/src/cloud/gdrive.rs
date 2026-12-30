//! Google Drive as a cloud backup destination.
//!
//! Sign-in is Google's flow for desktop apps: the browser opens Google's
//! consent page, Google sends the browser back to a one-off server on
//! 127.0.0.1, and the code it carries is swapped (with PKCE) for a refresh
//! token. That token is the destination's secret and lives in the OS
//! keychain like a WebDAV password.
//!
//! Uploads use Drive's resumable protocol in [`CHUNK`]-sized pieces, so a
//! 4 GB clip never sits in memory and a dropped connection picks up where
//! the server says it got to. Offload asks only for `drive.file`: it can see
//! and change the files it made, nothing else in the person's Drive.
//!
//! Every address comes from [`Endpoints`], so the tests run the whole thing
//! against a stand-in Drive on localhost (`tests/support/fake_drive.rs`).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::blocking::{Client, Response};
use reqwest::StatusCode;
use serde::Serialize;
use serde_json::{json, Value};

use super::target::{CloudTarget, CHUNK, STOPPED};

/// The one permission Offload asks for: files it created, nothing else.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
const FOLDER: &str = "application/vnd.google-apps.folder";
/// A person has this long to finish signing in in the browser.
pub const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

/// Where Google's services live. Tests point these at a local stand-in.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub auth: String,
    pub token: String,
    /// `…/drive/v3`
    pub api: String,
    /// `…/upload/drive/v3`
    pub upload: String,
}

impl Endpoints {
    pub fn google() -> Self {
        Self {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            api: "https://www.googleapis.com/drive/v3".into(),
            upload: "https://www.googleapis.com/upload/drive/v3".into(),
        }
    }
}

/// Offload's OAuth client, from the Google Cloud project that owns the
/// consent screen. For a desktop app Google issues a "secret" that isn't one
/// (it ships in every copy), so both are baked in at build time.
#[derive(Debug, Clone)]
pub struct OAuthClient {
    pub id: String,
    pub secret: String,
}

impl OAuthClient {
    /// The client this build was made with, or None when the build has none
    /// (set `OFFLOAD_GOOGLE_CLIENT_ID` and `OFFLOAD_GOOGLE_CLIENT_SECRET` when
    /// building).
    pub fn built_in() -> Option<Self> {
        let id = option_env!("OFFLOAD_GOOGLE_CLIENT_ID").unwrap_or("").trim();
        let secret = option_env!("OFFLOAD_GOOGLE_CLIENT_SECRET").unwrap_or("").trim();
        (!id.is_empty()).then(|| Self { id: id.into(), secret: secret.into() })
    }
}

pub const NOT_IN_BUILD: &str = "Google Drive isn't set up in this build of Offload yet.";

fn http() -> Client {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .expect("HTTP client")
}

// ---------------------------------------------------------------- sign-in

/// A sign-in waiting for the browser to come back.
pub struct SignIn {
    /// Open this in the person's browser.
    pub url: String,
    listener: TcpListener,
    redirect: String,
    state: String,
    verifier: String,
    endpoints: Endpoints,
    client: OAuthClient,
}

/// What a finished sign-in gives: the token to keep and whose Drive it is.
#[derive(Debug, Clone)]
pub struct Account {
    pub refresh_token: String,
    pub email: String,
}

/// The one-time code a finished browser sign-in carries, with what is needed
/// to swap it. Used once, never stored.
#[derive(Clone, Serialize)]
pub struct Grant {
    pub code: String,
    pub code_verifier: String,
    pub redirect_uri: String,
}

/// The oauth2 client for one sign-in. The secret goes in the form body, as
/// Google's installed-app flow expects, not in a Basic auth header.
fn oauth(
    endpoints: &Endpoints,
    client: &OAuthClient,
    redirect: &str,
) -> Result<oauth2::basic::BasicClient<oauth2::EndpointSet, oauth2::EndpointNotSet, oauth2::EndpointNotSet, oauth2::EndpointNotSet, oauth2::EndpointSet>, String> {
    use oauth2::{AuthType, AuthUrl, ClientId, ClientSecret, RedirectUrl, TokenUrl};
    let bad = |e: oauth2::url::ParseError| format!("Couldn't start the sign-in: {e}");
    let mut c = oauth2::basic::BasicClient::new(ClientId::new(client.id.clone()))
        .set_auth_uri(AuthUrl::new(endpoints.auth.clone()).map_err(bad)?)
        .set_token_uri(TokenUrl::new(endpoints.token.clone()).map_err(bad)?)
        .set_redirect_uri(RedirectUrl::new(redirect.to_string()).map_err(bad)?)
        .set_auth_type(AuthType::RequestBody);
    if !client.secret.is_empty() {
        c = c.set_client_secret(ClientSecret::new(client.secret.clone()));
    }
    Ok(c)
}

/// Start a sign-in: open a one-off server on 127.0.0.1 and build the consent
/// page address that sends the browser back to it.
pub fn begin_sign_in(endpoints: &Endpoints, client: &OAuthClient) -> Result<SignIn, String> {
    // A refresh token is asked for, so uploads keep working later.
    begin(endpoints, client, &[SCOPE], &[("access_type", "offline"), ("prompt", "consent")])
}

/// Start an app sign-in: the same round trip, asking only who the person is.
/// Finish it with [`SignIn::grant`]; the auth Worker does the code swap.
pub fn begin_identity_sign_in(endpoints: &Endpoints, client: &OAuthClient) -> Result<SignIn, String> {
    begin(endpoints, client, &["openid", "email", "profile"], &[("prompt", "select_account")])
}

fn begin(endpoints: &Endpoints, client: &OAuthClient, scopes: &[&str], extra: &[(&str, &str)]) -> Result<SignIn, String> {
    use oauth2::{CsrfToken, PkceCodeChallenge, Scope};
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Couldn't start the sign-in: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}");
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let oauth = oauth(endpoints, client, &redirect)?;
    let mut request = oauth
        .authorize_url(CsrfToken::new_random)
        .add_scopes(scopes.iter().map(|s| Scope::new((*s).into())))
        .set_pkce_challenge(challenge);
    for (name, value) in extra {
        request = request.add_extra_param(*name, *value);
    }
    let (url, state) = request.url();
    Ok(SignIn {
        url: url.to_string(),
        listener,
        redirect,
        state: state.secret().clone(),
        verifier: verifier.secret().clone(),
        endpoints: endpoints.clone(),
        client: client.clone(),
    })
}

/// oauth2's requests, sent with Offload's own reqwest client.
fn send(http: &Client, req: oauth2::HttpRequest) -> Result<oauth2::HttpResponse, reqwest::Error> {
    let (parts, body) = req.into_parts();
    let res = http.request(parts.method, parts.uri.to_string()).headers(parts.headers).body(body).send()?;
    let mut out = oauth2::http::Response::builder().status(res.status());
    for (name, value) in res.headers() {
        out = out.header(name, value);
    }
    let body = res.bytes()?.to_vec();
    Ok(out.body(body).expect("a status and headers from a real response"))
}

impl SignIn {
    /// Wait for the browser to come back (up to `wait`) and hand over the code
    /// without swapping it.
    pub fn grant(self, wait: Duration) -> Result<Grant, String> {
        let code = self.wait_for_code(wait)?;
        Ok(Grant { code, code_verifier: self.verifier, redirect_uri: self.redirect })
    }

    /// Wait for the browser to come back (up to `wait`), then swap the code
    /// for a refresh token and look up the account's address.
    pub fn finish(self, wait: Duration) -> Result<Account, String> {
        use oauth2::{AuthorizationCode, PkceCodeVerifier, RequestTokenError, TokenResponse};
        let code = self.wait_for_code(wait)?;
        let http = http();
        let token = oauth(&self.endpoints, &self.client, &self.redirect)?
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(PkceCodeVerifier::new(self.verifier.clone()))
            .request(&|req| send(&http, req))
            .map_err(|e| match e {
                RequestTokenError::ServerResponse(r) => format!("Google refused the sign-in ({}). Try signing in again.", r.error()),
                RequestTokenError::Request(_) => "Couldn't reach Google to finish signing in. Check the internet connection.".to_string(),
                _ => "Google sent an answer Offload couldn't read.".to_string(),
            })?;
        let refresh_token = token
            .refresh_token()
            .map(|t| t.secret().clone())
            .filter(|s| !s.is_empty())
            .ok_or("Google didn't hand over a sign-in that lasts. Try signing in again.")?;
        let access = token.access_token().secret().clone();
        let email = http
            .get(format!("{}/about", self.endpoints.api))
            .query(&[("fields", "user(emailAddress)")])
            .bearer_auth(access)
            .send()
            .ok()
            .filter(|r| r.status().is_success())
            .and_then(|r| r.json::<Value>().ok())
            .and_then(|v| v["user"]["emailAddress"].as_str().map(str::to_string))
            .unwrap_or_else(|| "Google account".into());
        Ok(Account { refresh_token, email })
    }

    fn wait_for_code(&self, wait: Duration) -> Result<String, String> {
        self.listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let deadline = Instant::now() + wait;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(result) = self.answer(stream) {
                        return result;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return Err("Signing in to Google took too long. Try again.".into());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(format!("The sign-in stopped: {e}")),
            }
        }
    }

    /// Read one request from the browser. None for anything that isn't the
    /// redirect (a favicon, a stray request), so the wait goes on.
    fn answer(&self, stream: TcpStream) -> Option<Result<String, String>> {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok()?;
        let target = line.split_whitespace().nth(1)?;
        let url = reqwest::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let (result, page) = if params.get("state") != Some(&self.state) {
            if !params.contains_key("code") && !params.contains_key("error") {
                return None;
            }
            (Err("The sign-in answer didn't match. Try again.".to_string()), "Something went wrong. Go back to Offload and try again.")
        } else if let Some(code) = params.get("code") {
            (Ok(code.clone()), "Signed in. You can close this tab and go back to Offload.")
        } else if params.get("error").map(String::as_str) == Some("access_denied") {
            (Err("Google sign-in was cancelled.".to_string()), "Sign-in cancelled. You can close this tab.")
        } else {
            (Err(format!("Google refused the sign-in ({}).", params.get("error").map(String::as_str).unwrap_or("no reason given"))), "Google refused the sign-in. Go back to Offload.")
        };
        let body = format!("<!doctype html><meta charset=utf-8><title>Offload</title><body style=\"font:16px system-ui;margin:4em;text-align:center\"><p>{page}</p>");
        let mut out = stream;
        let _ = out.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
        Some(result)
    }
}


// ---------------------------------------------------------------- uploads

/// One person's Drive, under a folder of their choosing ("Offload" unless
/// they name another).
pub struct DriveTarget {
    http: Client,
    endpoints: Endpoints,
    client: OAuthClient,
    refresh_token: String,
    root: Vec<String>,
    token: Mutex<Option<(String, Instant)>>,
    /// Folder path ("" is the root folder) → Drive id, as found or made.
    folders: Mutex<HashMap<String, String>>,
}

impl DriveTarget {
    pub fn new(endpoints: Endpoints, client: OAuthClient, refresh_token: &str, root: &str) -> Self {
        let root: Vec<String> = root.split('/').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
        let root = if root.is_empty() { vec!["Offload".to_string()] } else { root };
        Self { http: http(), endpoints, client, refresh_token: refresh_token.into(), root, token: Mutex::new(None), folders: Mutex::new(HashMap::new()) }
    }

    /// A fresh access token, refreshed a minute before Google expires it.
    fn access(&self, force: bool) -> Result<String, String> {
        let mut slot = self.token.lock().unwrap();
        if let Some((token, until)) = slot.as_ref() {
            if !force && Instant::now() < *until {
                return Ok(token.clone());
            }
        }
        let res = self
            .http
            .post(&self.endpoints.token)
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", self.refresh_token.as_str()),
                ("client_id", self.client.id.as_str()),
                ("client_secret", self.client.secret.as_str()),
            ])
            .send()
            .map_err(|_| "Couldn't reach Google. Check the internet connection.".to_string())?;
        if matches!(res.status(), StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED) {
            return Err("Google no longer accepts this sign-in. Remove the destination and sign in again.".into());
        }
        let v = json_of(res)?;
        let token = v["access_token"].as_str().ok_or("Google's sign-in answer had no access token.")?.to_string();
        let life = v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60).max(30);
        *slot = Some((token.clone(), Instant::now() + Duration::from_secs(life)));
        Ok(token)
    }

    /// Send a request with the access token; on 401 refresh once and resend.
    fn send(&self, build: impl Fn(&Client) -> reqwest::blocking::RequestBuilder) -> Result<Response, String> {
        let mut force = false;
        loop {
            let token = self.access(force)?;
            let res = build(&self.http).bearer_auth(&token).send().map_err(|e| net(&e))?;
            if res.status() == StatusCode::UNAUTHORIZED && !force {
                force = true;
                continue;
            }
            return Ok(res);
        }
    }

    /// The child of `parent` called `name`, if there is one: (id, size).
    fn find(&self, parent: &str, name: &str, folder: bool) -> Result<Option<(String, Option<u64>)>, String> {
        let mut q = format!("name = '{}' and '{}' in parents and trashed = false", escape(name), escape(parent));
        if folder {
            q.push_str(&format!(" and mimeType = '{FOLDER}'"));
        }
        let url = format!("{}/files", self.endpoints.api);
        let res = self.send(|h| h.get(&url).query(&[("q", q.as_str()), ("fields", "files(id,size,mimeType)"), ("spaces", "drive"), ("pageSize", "10")]))?;
        let v = json_of(res)?;
        Ok(v["files"].as_array().and_then(|f| f.first()).map(|f| {
            let size = f["size"].as_str().and_then(|s| s.parse().ok()).or_else(|| f["size"].as_u64());
            (f["id"].as_str().unwrap_or_default().to_string(), size)
        }))
    }

    fn make_folder(&self, parent: &str, name: &str) -> Result<String, String> {
        let url = format!("{}/files", self.endpoints.api);
        let body = json!({"name": name, "mimeType": FOLDER, "parents": [parent]});
        let v = json_of(self.send(|h| h.post(&url).query(&[("fields", "id")]).json(&body))?)?;
        v["id"].as_str().map(str::to_string).ok_or_else(|| "Drive didn't make the folder.".into())
    }

    /// The Drive id of `dirs` (inside the root folder), made if `create`.
    /// None when it doesn't exist and `create` is false.
    fn folder(&self, dirs: &[&str], create: bool) -> Result<Option<String>, String> {
        let mut parts: Vec<&str> = self.root.iter().map(String::as_str).collect();
        parts.extend_from_slice(dirs);
        let mut parent = "root".to_string();
        for i in 0..parts.len() {
            let key = parts[..=i].join("/");
            if let Some(id) = self.folders.lock().unwrap().get(&key) {
                parent = id.clone();
                continue;
            }
            let id = match self.find(&parent, parts[i], true)? {
                Some((id, _)) => id,
                None if create => self.make_folder(&parent, parts[i])?,
                None => return Ok(None),
            };
            self.folders.lock().unwrap().insert(key, id.clone());
            parent = id;
        }
        Ok(Some(parent))
    }

    /// Start a resumable upload; returns the session address. Replaces the
    /// contents of `existing` instead of adding a second file of that name.
    fn open_session(&self, parent: &str, name: &str, existing: Option<&str>, size: u64) -> Result<String, String> {
        let res = match existing {
            Some(id) => {
                let url = format!("{}/files/{id}", self.endpoints.upload);
                self.send(|h| h.patch(&url).query(&[("uploadType", "resumable"), ("fields", "id,size")]).header("X-Upload-Content-Length", size).json(&json!({})))?
            }
            None => {
                let url = format!("{}/files", self.endpoints.upload);
                let body = json!({"name": name, "parents": [parent]});
                self.send(|h| h.post(&url).query(&[("uploadType", "resumable"), ("fields", "id,size")]).header("X-Upload-Content-Length", size).json(&body))?
            }
        };
        if !res.status().is_success() {
            return Err(drive_error(res));
        }
        res.headers().get("location").and_then(|v| v.to_str().ok()).map(str::to_string).ok_or_else(|| "Drive didn't start the upload.".into())
    }

    /// How many bytes the session holds, asked after a dropped connection.
    /// Some(total) once it's complete.
    fn received(&self, session: &str, total: u64) -> Result<u64, String> {
        let res = self.send(|h| h.put(session).header("Content-Range", format!("bytes */{total}")).header("Content-Length", 0))?;
        match res.status().as_u16() {
            200 | 201 => Ok(total),
            308 => Ok(next_offset(&res)),
            _ => Err(drive_error(res)),
        }
    }
}

/// The byte after the last one a 308 says it has (`Range: bytes=0-N`).
fn next_offset(res: &Response) -> u64 {
    res.headers()
        .get("range")
        .and_then(|v| v.to_str().ok())
        .and_then(|r| r.rsplit('-').next())
        .and_then(|n| n.parse::<u64>().ok())
        .map_or(0, |n| n + 1)
}

/// Split "2026-10-12/clip.mp4" into its folders and its file name.
fn split(remote: &str) -> (Vec<&str>, &str) {
    let mut parts: Vec<&str> = remote.split('/').filter(|p| !p.is_empty()).collect();
    let name = parts.pop().unwrap_or("");
    (parts, name)
}

/// Quote a value inside a Drive search: backslash and single quote.
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

fn net(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "Google Drive didn't answer in time.".into()
    } else {
        "Couldn't reach Google Drive. Check the internet connection.".into()
    }
}

fn json_of(res: Response) -> Result<Value, String> {
    if !res.status().is_success() {
        return Err(drive_error(res));
    }
    res.json::<Value>().map_err(|_| "Google sent an answer Offload couldn't read.".to_string())
}

/// Drive's errors, in words a person can act on.
fn drive_error(res: Response) -> String {
    let status = res.status();
    let v: Value = res.json().unwrap_or_default();
    let reason = v["error"]["errors"][0]["reason"].as_str().or_else(|| v["error"]["status"].as_str()).unwrap_or("");
    match (status.as_u16(), reason) {
        (403, "storageQuotaExceeded") | (_, "storageQuotaExceeded") => "The Google Drive is full.".into(),
        (429, _) | (403, "rateLimitExceeded" | "userRateLimitExceeded") => "Google Drive is limiting requests; try again in a minute.".into(),
        (401 | 403, _) => "Google Drive refused the write. Remove the destination and sign in again.".into(),
        (404, _) => "The folder on Google Drive is gone.".into(),
        _ => format!("Google Drive answered {status}."),
    }
}

impl CloudTarget for DriveTarget {
    fn remote_size(&self, remote: &str) -> Result<Option<u64>, String> {
        let (dirs, name) = split(remote);
        let Some(parent) = self.folder(&dirs, false)? else { return Ok(None) };
        Ok(self.find(&parent, name, false)?.map(|(_, size)| size.unwrap_or(0)))
    }

    fn upload(&self, local: &Path, remote: &str, sent: &dyn Fn(u64), stop: &dyn Fn() -> bool) -> Result<u64, String> {
        let (dirs, name) = split(remote);
        if name.is_empty() {
            return Err("Nothing to upload.".into());
        }
        let mut file = std::fs::File::open(local).map_err(|e| format!("Couldn't read {}: {e}", local.display()))?;
        let total = file.metadata().map_err(|e| e.to_string())?.len();
        let parent = self.folder(&dirs, true)?.ok_or("Drive didn't make the folder.")?;
        let existing = self.find(&parent, name, false)?.map(|(id, _)| id);
        let session = self.open_session(&parent, name, existing.as_deref(), total)?;

        let mut offset = 0u64;
        let mut buf = vec![0u8; CHUNK];
        let mut retries = 0;
        loop {
            if stop() {
                // Cancels the session: Drive keeps nothing of a stopped upload.
                let _ = self.http.delete(&session).send();
                return Err(STOPPED.to_string());
            }
            use std::io::Seek;
            file.seek(std::io::SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            let want = (total - offset).min(CHUNK as u64) as usize;
            let mut n = 0;
            while n < want {
                match file.read(&mut buf[n..want]) {
                    Ok(0) => break,
                    Ok(k) => n += k,
                    Err(e) => return Err(format!("Couldn't read {}: {e}", local.display())),
                }
            }
            if n < want {
                return Err(format!("{} got shorter while it was being sent.", local.display()));
            }
            let range = if total == 0 { "bytes */0".to_string() } else { format!("bytes {offset}-{}/{total}", offset + n as u64 - 1) };
            let body = buf[..n].to_vec();
            let res = self.send(|h| h.put(&session).header("Content-Range", range.as_str()).body(body.clone()));
            let failure: String = match res {
                Ok(r) => match r.status().as_u16() {
                    200 | 201 => {
                        sent(total);
                        return Ok(total);
                    }
                    308 if next_offset(&r) > offset => {
                        offset = next_offset(&r);
                        retries = 0;
                        sent(offset);
                        continue;
                    }
                    308 => "Google Drive didn't keep the last piece.".to_string(),
                    404 | 410 => return Err("Google Drive dropped the upload; it will start again next time.".into()),
                    500..=599 => drive_error(r),
                    _ => return Err(drive_error(r)),
                },
                Err(e) => e,
            };
            // A dropped connection or a 5xx: ask Drive what it kept, then go on
            // from there. Four tries, waiting a little longer each time.
            retries += 1;
            if retries > 4 {
                return Err(failure);
            }
            std::thread::sleep(Duration::from_millis(250 * (1 << retries)));
            match self.received(&session, total) {
                Ok(at) if at >= total && total > 0 => {
                    sent(total);
                    return Ok(total);
                }
                Ok(at) => {
                    offset = at;
                    sent(offset);
                }
                Err(_) => {} // try the same piece again
            }
        }
    }

    fn check(&self) -> Result<(), String> {
        let parent = self.folder(&[], true)?.ok_or("Drive didn't make the folder.")?;
        let url = format!("{}/files", self.endpoints.upload);
        let metadata = json!({"name": ".offload-check", "parents": [parent]}).to_string();
        let boundary = "offload-check-boundary";
        let body = format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: text/plain\r\n\r\nok\r\n--{boundary}--\r\n");
        let res = self.send(|h| h.post(&url).query(&[("uploadType", "multipart"), ("fields", "id")]).header("Content-Type", format!("multipart/related; boundary={boundary}")).body(body.clone()))?;
        let id = json_of(res)?["id"].as_str().unwrap_or_default().to_string();
        if !id.is_empty() {
            let url = format!("{}/files/{id}", self.endpoints.api);
            let _ = self.send(|h| h.delete(&url));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_paths_split_into_folders_and_a_name() {
        assert_eq!(split("2026-10-12/4K 60fps/clip.mp4"), (vec!["2026-10-12", "4K 60fps"], "clip.mp4"));
        assert_eq!(split("clip.mp4"), (vec![], "clip.mp4"));
    }

    #[test]
    fn search_values_are_quoted() {
        assert_eq!(escape("Mic's clips"), "Mic\\'s clips");
        assert_eq!(escape("a\\b"), "a\\\\b");
    }

    #[test]
    fn the_root_folder_defaults_to_offload() {
        let t = DriveTarget::new(Endpoints::google(), OAuthClient { id: "x".into(), secret: "y".into() }, "r", " / ");
        assert_eq!(t.root, vec!["Offload"]);
        let t = DriveTarget::new(Endpoints::google(), OAuthClient { id: "x".into(), secret: "y".into() }, "r", "Footage/Osmo/");
        assert_eq!(t.root, vec!["Footage", "Osmo"]);
    }

    #[test]
    fn sign_in_asks_only_for_files_offload_makes() {
        let s = begin_sign_in(&Endpoints::google(), &OAuthClient { id: "client".into(), secret: "s".into() }).unwrap();
        let url = reqwest::Url::parse(&s.url).unwrap();
        let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(q["scope"], SCOPE);
        assert_eq!(q["code_challenge_method"], "S256");
        assert!(q["redirect_uri"].starts_with("http://127.0.0.1:"));
        assert_eq!(q["code_challenge"].len(), 43, "base64url of a SHA-256, no padding");
    }

    #[test]
    fn app_sign_in_asks_only_who_the_person_is() {
        let s = begin_identity_sign_in(&Endpoints::google(), &OAuthClient { id: "client".into(), secret: "s".into() }).unwrap();
        let url = reqwest::Url::parse(&s.url).unwrap();
        let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(q["scope"], "openid email profile");
        assert!(!q.contains_key("access_type"), "no lasting access to anything");
    }
}
