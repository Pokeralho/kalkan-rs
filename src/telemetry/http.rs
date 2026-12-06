//! HTTP mínimo e multiplataforma (letras, clima, capa remota do MPRIS).
//! Windows usa o `HttpClient` do WinRT; Linux usa `ureq` (rustls).

pub const USER_AGENT: &str = "kalkan-rs (display AIO; https://github.com/Pokeralho/kalkan-rs)";

#[cfg(windows)]
pub struct Http {
    client: windows::Web::Http::HttpClient,
}

#[cfg(windows)]
impl Http {
    pub fn new() -> anyhow::Result<Self> {
        use windows::core::HSTRING;
        let client = windows::Web::Http::HttpClient::new()?;
        if let Ok(h) = client.DefaultRequestHeaders() {
            let _ = h.UserAgent().and_then(|ua| ua.TryParseAdd(&HSTRING::from(USER_AGENT)));
        }
        Ok(Self { client })
    }

    pub fn get_string(&self, url: &str) -> anyhow::Result<String> {
        use windows::core::HSTRING;
        use windows::Foundation::Uri;
        Ok(self.client.GetStringAsync(&Uri::CreateUri(&HSTRING::from(url))?)?.get()?.to_string_lossy())
    }
}

#[cfg(target_os = "linux")]
pub struct Http {
    agent: ureq::Agent,
}

#[cfg(target_os = "linux")]
impl Http {
    pub fn new() -> anyhow::Result<Self> {
        let agent = ureq::AgentBuilder::new()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(15))
            .build();
        Ok(Self { agent })
    }

    pub fn get_string(&self, url: &str) -> anyhow::Result<String> {
        Ok(self.agent.get(url).call()?.into_string()?)
    }

    /// Corpo binário (capas de álbum), limitado a `max` bytes.
    pub fn get_bytes(&self, url: &str, max: u64) -> anyhow::Result<Vec<u8>> {
        use std::io::Read;
        let mut buf = Vec::new();
        self.agent.get(url).call()?.into_reader().take(max).read_to_end(&mut buf)?;
        Ok(buf)
    }
}
