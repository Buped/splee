use std::env;

/// The value in backend/.env.example. Keep the two in sync.
const EXAMPLE_APP_SECRET: &str = "dev-only-change-me-0123456789abcdef";

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub app_secret: String,
    /// Where the Next.js app is served. Used for links in emails (unsubscribe).
    pub public_url: String,
    /// Where unsubscribe links point. PUBLIC_URL unless set, for a host whose app isn't reachable from the internet.
    pub unsubscribe_url: String,
    /// UNSUBSCRIBE_REPLY: when set, outreach asks people to reply to unsubscribe instead of linking to a page, with this
    /// line as the footer and a mailto List-Unsubscribe header. For a Splee nobody can reach from the internet.
    pub unsubscribe_reply: Option<String>,
    pub bind_addr: String,
    pub agent_model: String,
    pub agent_concurrency: usize,
    /// AGENT_BUDGET_SCALE: multiplies every agent call's max_budget_usd. 1 unless set; must be positive.
    pub agent_budget_scale: f64,
    /// Off for a test backend on a database with live campaigns: approved emails wait instead of going out.
    pub sending_enabled: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let public_url = env::var("PUBLIC_URL").unwrap_or_else(|_| "http://localhost:3333".into());
        let cfg = Self {
            database_url: env::var("DATABASE_URL")?,
            app_secret: env::var("APP_SECRET")?,
            unsubscribe_url: env::var("UNSUBSCRIBE_URL").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| public_url.clone()),
            unsubscribe_reply: env::var("UNSUBSCRIBE_REPLY").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            public_url,
            bind_addr: env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into()),
            agent_model: env::var("AGENT_MODEL").unwrap_or_else(|_| "claude-sonnet-5-5".into()),
            agent_concurrency: env::var("AGENT_CONCURRENCY").ok().and_then(|v| v.parse().ok()).unwrap_or(2),
            agent_budget_scale: env::var("AGENT_BUDGET_SCALE").ok().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0).unwrap_or(1.0),
            sending_enabled: env::var("SENDING_ENABLED").map(|v| v != "false").unwrap_or(true),
        };
        cfg.check_app_secret()?;
        Ok(cfg)
    }

    /// Local dev runs on the example secret, so this only bites on an HTTPS deployment, where the example
    /// (public in the repo) or a short value would let anyone decrypt the saved mailbox passwords.
    fn check_app_secret(&self) -> anyhow::Result<()> {
        let weak = self.app_secret == EXAMPLE_APP_SECRET || self.app_secret.len() < 32;
        anyhow::ensure!(
            !(self.public_url.starts_with("https://") && weak),
            "APP_SECRET is the example value or shorter than 32 characters. Set a long random one, e.g. `openssl rand -hex 32`."
        );
        Ok(())
    }

    /// What tests start from: no agents and nothing sent. Set the fields a test cares about and fill the rest with
    /// `..Config::test()`.
    #[cfg(test)]
    pub fn test() -> Self {
        Self {
            database_url: String::new(),
            app_secret: "test-secret".into(),
            public_url: String::new(),
            unsubscribe_url: String::new(),
            unsubscribe_reply: None,
            bind_addr: String::new(),
            agent_model: String::new(),
            agent_concurrency: 0,
            agent_budget_scale: 1.0,
            sending_enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(public_url: &str, app_secret: &str) -> Config {
        Config {
            app_secret: app_secret.into(),
            public_url: public_url.into(),
            unsubscribe_url: public_url.into(),
            unsubscribe_reply: None,
            agent_concurrency: 1,
            agent_budget_scale: 1.0,
            ..Config::test()
        }
    }

    #[test]
    fn https_deployments_need_a_real_app_secret() {
        let strong = "4f9c2a7e1b3d5f6a8c0e2b4d6f8a1c3e";
        assert!(cfg("https://splee.example.com", EXAMPLE_APP_SECRET).check_app_secret().is_err());
        assert!(cfg("https://splee.example.com", "short").check_app_secret().is_err());
        assert!(cfg("https://splee.example.com", strong).check_app_secret().is_ok());
        assert!(cfg("http://localhost:3333", EXAMPLE_APP_SECRET).check_app_secret().is_ok());
    }
}
