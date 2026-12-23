//! Música tocando no Linux via MPRIS (D-Bus da sessão): Spotify, Firefox,
//! Chromium, VLC, mpv (com mpv-mpris) e qualquer player compatível.

use super::lyrics::{LyricsService, Query};
use super::media::{art_id, clear, demo, extract_palette, square_art, AlbumArt};
use super::Snapshot;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::blocking::{fdo::DBusProxy, Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";

fn as_string(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.to_string()),
        Value::ObjectPath(p) => Some(p.to_string()),
        Value::Value(inner) => as_string(inner),
        _ => None,
    }
}

fn as_strings(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(as_string).collect(),
        Value::Value(inner) => as_strings(inner),
        other => as_string(other).into_iter().collect(),
    }
}

fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::I64(x) => Some(*x),
        Value::U64(x) => Some(*x as i64),
        Value::I32(x) => Some(*x as i64),
        Value::U32(x) => Some(*x as i64),
        Value::F64(x) => Some(*x as i64),
        Value::Value(inner) => as_i64(inner),
        _ => None,
    }
}

/// Decodifica `file:///caminho%20com%20espaços` → caminho local.
fn file_url_path(url: &str) -> Option<std::path::PathBuf> {
    let raw = url.strip_prefix("file://")?;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&raw[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(std::path::PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
}

fn load_art(url: &str) -> Option<Arc<AlbumArt>> {
    let bytes = if url.starts_with("file://") {
        std::fs::read(file_url_path(url)?).ok()?
    } else if url.starts_with("http://") || url.starts_with("https://") {
        super::http::Http::new().ok()?.get_bytes(url, 16 << 20).ok()?
    } else {
        return None;
    };
    let img = square_art(&image::load_from_memory(&bytes).ok()?.to_rgba8());
    let palette = extract_palette(&img);
    Some(Arc::new(AlbumArt { id: art_id(&img), img, palette }))
}

struct Track {
    title: String,
    artist: String,
    album: String,
    playing: bool,
    position: Option<f64>,
    duration: Option<f64>,
    art_url: String,
}

pub struct MediaCollector {
    conn: Option<Connection>,
    last_try: Option<Instant>,
    /// Player escolhido por último (preferido enquanto continuar ativo).
    current: Option<String>,
    track_key: String,
    art_url: String,
    /// Capa carregada em segundo plano: (url, capa).
    art: Arc<Mutex<Option<(String, Option<Arc<AlbumArt>>)>>>,
    lyrics: Option<LyricsService>,
}

impl MediaCollector {
    /// Liga/desliga a busca de letras.
    pub fn set_lyrics(&mut self, on: bool) {
        self.lyrics = on.then(LyricsService::new);
    }

    pub fn new(lyrics: bool) -> Self {
        Self {
            conn: None,
            last_try: None,
            current: None,
            track_key: String::new(),
            art_url: String::new(),
            art: Arc::default(),
            lyrics: lyrics.then(LyricsService::new),
        }
    }

    fn connection(&mut self) -> Option<Connection> {
        if self.conn.is_none() && self.last_try.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            self.last_try = Some(Instant::now());
            match Connection::session() {
                Ok(c) => self.conn = Some(c),
                Err(e) => log::debug!("D-Bus da sessão indisponível: {e}"),
            }
        }
        self.conn.clone()
    }

    fn player(conn: &Connection, name: &str) -> zbus::Result<Proxy<'static>> {
        Proxy::new(conn, name.to_string(), "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player")
    }

    /// Escolhe o player: um que esteja tocando (o atual tem preferência), senão um pausado.
    fn pick(&mut self, conn: &Connection) -> zbus::Result<Option<(String, Proxy<'static>, String)>> {
        let names: Vec<String> = DBusProxy::new(conn)?
            .list_names()?
            .into_iter()
            .map(|n| n.to_string())
            .filter(|n| n.starts_with(PREFIX))
            .collect();
        let mut best: Option<(u8, String, Proxy<'static>, String)> = None;
        for n in names {
            let Ok(p) = Self::player(conn, &n) else { continue };
            let status: String = p.get_property("PlaybackStatus").unwrap_or_default();
            let mut score = match status.as_str() {
                "Playing" => 4,
                "Paused" => 2,
                _ => 0,
            };
            if self.current.as_deref() == Some(n.as_str()) {
                score += 1;
            }
            if score > 0 && best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, n, p, status));
            }
        }
        Ok(best.map(|(_, n, p, s)| (n, p, s)))
    }

    fn read(p: &Proxy<'static>, status: &str) -> Track {
        let meta: HashMap<String, OwnedValue> = p.get_property("Metadata").unwrap_or_default();
        let get = |k: &str| meta.get(k).map(|v| &**v);
        let duration = get("mpris:length").and_then(as_i64).filter(|&l| l > 0).map(|l| l as f64 / 1e6);
        let position = p.get_property::<i64>("Position").ok().filter(|&x| x >= 0).map(|x| x as f64 / 1e6);
        Track {
            title: get("xesam:title").and_then(as_string).unwrap_or_default(),
            artist: get("xesam:artist").map(as_strings).unwrap_or_default().join(", "),
            album: get("xesam:album").and_then(as_string).unwrap_or_default(),
            playing: status == "Playing",
            position: position.map(|x| duration.map_or(x, |d| x.min(d))),
            duration,
            art_url: get("mpris:artUrl").and_then(as_string).unwrap_or_default(),
        }
    }

    pub fn update(&mut self, s: &mut Snapshot) {
        if std::env::var_os("KALKAN_DEMO_MEDIA").is_some() {
            return demo(s);
        }
        let Some(conn) = self.connection() else { return clear(s) };
        let (name, proxy, status) = match self.pick(&conn) {
            Ok(Some(x)) => x,
            Ok(None) => return clear(s),
            Err(e) => {
                log::debug!("MPRIS: {e}");
                self.conn = None;
                return clear(s);
            }
        };
        self.current = Some(name);
        let t = Self::read(&proxy, &status);
        if t.title.is_empty() {
            return clear(s);
        }

        let key = format!("{}\u{1f}{}\u{1f}{}", t.title, t.artist, t.album);
        if key != self.track_key {
            self.track_key = key.clone();
        }
        // Capa: carregada fora desta thread quando a URL muda.
        if t.art_url != self.art_url {
            self.art_url = t.art_url.clone();
            *self.art.lock().unwrap() = None;
            if !t.art_url.is_empty() {
                let (url, cell) = (t.art_url.clone(), self.art.clone());
                let _ = std::thread::Builder::new().name("album-art".into()).spawn(move || {
                    let art = load_art(&url);
                    if art.is_none() {
                        log::debug!("capa indisponível: {url}");
                    }
                    *cell.lock().unwrap() = Some((url, art));
                });
            }
        }
        let art = match &*self.art.lock().unwrap() {
            Some((u, a)) if *u == self.art_url => a.clone(),
            _ => None,
        };

        if let Some(ly) = &mut self.lyrics {
            if t.duration.is_some() {
                ly.request(Query {
                    key: key.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    duration: t.duration,
                });
            }
        }

        s.media_active = true;
        s.media_playing = t.playing;
        s.media_title = t.title;
        s.media_artist = t.artist;
        s.media_album = t.album;
        s.media_position = t.position;
        s.media_duration = t.duration;
        s.media_sampled = Some(Instant::now());
        s.media_art = art;
        s.lyrics = self.lyrics.as_ref().and_then(|l| l.get(&key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls() {
        assert_eq!(file_url_path("file:///tmp/a%20b.png").unwrap(), std::path::PathBuf::from("/tmp/a b.png"));
        assert!(file_url_path("https://x").is_none());
    }
}
