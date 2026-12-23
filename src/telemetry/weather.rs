//! Clima atual via Open-Meteo (sem chave de API), usando o `HttpClient` do
//! WinRT – nenhuma dependência HTTP extra. Desativado até que `weather_lat` e
//! `weather_lon` sejam definidos no `config.toml`.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Weather {
    pub temp: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: u32,
}

pub fn describe(code: u32) -> &'static str {
    match code {
        0 => "Céu limpo",
        1 => "Poucas nuvens",
        2 => "Parcialmente nublado",
        3 => "Nublado",
        45 | 48 => "Neblina",
        51..=57 => "Garoa",
        61..=67 => "Chuva",
        71..=77 => "Neve",
        80..=82 => "Pancadas de chuva",
        85 | 86 => "Pancadas de neve",
        95..=99 => "Tempestade",
        _ => "—",
    }
}

fn fetch(lat: f64, lon: f64) -> anyhow::Result<Weather> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}\
         &current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m"
    );
    let body = super::http::Http::new()?.get_string(&url)?;
    let v: serde_json::Value = serde_json::from_str(&body)?;
    let c = &v["current"];
    Ok(Weather {
        temp: c["temperature_2m"].as_f64().unwrap_or(f64::NAN),
        humidity: c["relative_humidity_2m"].as_f64().unwrap_or(f64::NAN),
        wind: c["wind_speed_10m"].as_f64().unwrap_or(f64::NAN),
        code: c["weather_code"].as_u64().unwrap_or(999) as u32,
    })
}

/// Clima de um lugar. A busca roda em thread própria, que termina sozinha
/// quando o serviço é descartado (ex.: a cidade mudou).
pub struct Service {
    cell: Option<Arc<Mutex<Option<Weather>>>>,
}

impl Service {
    pub fn new(at: Option<(f64, f64)>) -> Self {
        let cell = at.map(|(lat, lon)| {
            let cell = Arc::default();
            let weak = Arc::downgrade(&cell);
            let _ = std::thread::Builder::new().name("weather".into()).spawn(move || refresh_loop(lat, lon, weak));
            cell
        });
        Self { cell }
    }

    pub fn update(&self, s: &mut super::Snapshot) {
        let w = self.cell.as_ref().and_then(|c| c.lock().unwrap().clone());
        s.weather_temp = w.as_ref().map(|w| w.temp);
        s.weather_humidity = w.as_ref().map(|w| w.humidity);
        s.weather_wind = w.as_ref().map(|w| w.wind);
        s.weather_desc = w.map(|w| describe(w.code).to_string()).unwrap_or_default();
    }
}

/// Atualiza a cada 15 min (5 min após falha).
fn refresh_loop(lat: f64, lon: f64, out: Weak<Mutex<Option<Weather>>>) {
    loop {
        let r = fetch(lat, lon);
        let Some(cell) = out.upgrade() else { return };
        let wait = match r {
            Ok(w) => {
                log::debug!("clima: {:.1}°C {}", w.temp, describe(w.code));
                *cell.lock().unwrap() = Some(w);
                15 * 60
            }
            Err(e) => {
                log::warn!("clima indisponível: {e:#}");
                5 * 60
            }
        };
        drop(cell);
        std::thread::sleep(Duration::from_secs(wait));
    }
}

/// Cidade encontrada pela busca por nome.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

/// Procura cidades pelo nome (geocodificação do Open-Meteo, sem chave).
pub fn search_city(name: &str) -> anyhow::Result<Vec<Place>> {
    let q: String = name.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={q}&count=6&language=pt&format=json");
    Ok(parse_places(&serde_json::from_str(&super::http::Http::new()?.get_string(&url)?)?))
}

fn parse_places(v: &serde_json::Value) -> Vec<Place> {
    let items = v["results"].as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter_map(|r| {
            let parts: Vec<&str> = ["name", "admin1", "country"].iter().filter_map(|k| r[*k].as_str()).collect();
            Some(Place { name: parts.join(", "), lat: r["latitude"].as_f64()?, lon: r["longitude"].as_f64()? })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn places() {
        let v = serde_json::json!({ "results": [
            { "name": "Bauru", "admin1": "São Paulo", "country": "Brasil", "latitude": -22.3, "longitude": -49.0 },
            { "name": "sem coordenadas" }
        ]});
        let p = super::parse_places(&v);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].name, "Bauru, São Paulo, Brasil");
        assert!(super::parse_places(&serde_json::json!({})).is_empty());
    }
}
