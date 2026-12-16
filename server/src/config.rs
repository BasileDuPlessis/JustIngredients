//! # Unified Application Configuration
//!
//! This module provides a centralized configuration system that consolidates
//! all application settings into a single, structured configuration object.
//! It supports loading from environment variables, validation, and provides
//! a clean interface for accessing configuration throughout the application.

use crate::errors::{AppError, AppResult};
use crate::extraction::ExtractionConfig;
use serde::{Deserialize, Serialize};
use std::env;

/// Bot-specific configuration settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotConfig {
    /// Telegram bot token
    pub token: String,
    /// HTTP client timeout in seconds
    pub http_timeout_secs: u64,
    /// How long a delivered message is remembered to drop a duplicate delivery, in seconds
    pub deduplication_ttl_secs: u64,
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            token: String::new(),
            http_timeout_secs: 30,
            deduplication_ttl_secs: 300, // 5 minutes
        }
    }
}

impl BotConfig {
    /// Validate bot configuration
    pub fn validate(&self) -> AppResult<()> {
        if self.token.trim().is_empty() {
            return Err(AppError::Config("Bot token cannot be empty".to_string()));
        }

        // Basic bot token format validation
        if !self.token.contains(':') {
            return Err(AppError::Config(
                "Bot token format is invalid. Expected format: 'bot_id:bot_token'".to_string(),
            ));
        }

        let parts: Vec<&str> = self.token.split(':').collect();
        if parts.len() != 2 {
            return Err(AppError::Config(
                "Bot token format is invalid. Expected format: 'bot_id:bot_token'".to_string(),
            ));
        }

        // Validate bot ID is numeric
        if parts[0].parse::<u64>().is_err() {
            return Err(AppError::Config(
                "Bot token bot ID must be numeric".to_string(),
            ));
        }

        // Validate bot token length
        if parts[1].len() < 20 {
            return Err(AppError::Config(
                "Bot token appears to be too short. Please verify it's a valid token".to_string(),
            ));
        }

        if self.http_timeout_secs == 0 {
            return Err(AppError::Config("HTTP timeout cannot be 0".to_string()));
        }

        if self.http_timeout_secs > 300 {
            return Err(AppError::Config(
                "HTTP timeout cannot be greater than 300 seconds".to_string(),
            ));
        }

        if self.deduplication_ttl_secs == 0 {
            return Err(AppError::Config(
                "Deduplication TTL cannot be 0".to_string(),
            ));
        }

        Ok(())
    }
}

/// Database configuration settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    /// PostgreSQL connection URL
    pub url: String,
    /// Maximum number of connections in the pool
    pub max_connections: u32,
    /// Connection timeout in seconds
    pub connect_timeout_secs: u64,
    /// Minimum number of idle connections
    pub min_connections: u32,
    /// Maximum lifetime of a connection in seconds
    pub max_lifetime_secs: Option<u64>,
    /// Maximum time a connection can be idle in seconds
    pub idle_timeout_secs: Option<u64>,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            max_connections: 10,
            connect_timeout_secs: 30,
            min_connections: 1,
            max_lifetime_secs: Some(1800), // 30 minutes
            idle_timeout_secs: Some(600),  // 10 minutes
        }
    }
}

impl DatabaseConfig {
    /// Validate database configuration
    pub fn validate(&self) -> AppResult<()> {
        if self.url.trim().is_empty() {
            return Err(AppError::Config("Database URL cannot be empty".to_string()));
        }

        // Basic PostgreSQL URL validation
        if !self.url.starts_with("postgresql://") && !self.url.starts_with("postgres://") {
            return Err(AppError::Config(
                "Database URL must start with 'postgresql://' or 'postgres://'".to_string(),
            ));
        }

        // Check for required components
        let url_parts: Vec<&str> = self.url.split("://").collect();
        if url_parts.len() != 2 {
            return Err(AppError::Config(
                "Database URL format is invalid".to_string(),
            ));
        }

        let connection_part = url_parts[1];
        if !connection_part.contains('@') {
            return Err(AppError::Config(
                "Database URL must contain authentication information".to_string(),
            ));
        }

        if self.max_connections == 0 {
            return Err(AppError::Config("Max connections cannot be 0".to_string()));
        }

        if self.max_connections > 100 {
            return Err(AppError::Config(
                "Max connections cannot be greater than 100".to_string(),
            ));
        }

        if self.connect_timeout_secs == 0 {
            return Err(AppError::Config("Connect timeout cannot be 0".to_string()));
        }

        if self.connect_timeout_secs > 300 {
            return Err(AppError::Config(
                "Connect timeout cannot be greater than 300 seconds".to_string(),
            ));
        }

        if self.min_connections > self.max_connections {
            return Err(AppError::Config(
                "Min connections cannot be greater than max connections".to_string(),
            ));
        }

        Ok(())
    }
}

/// Server configuration for health checks and metrics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Health check server port
    pub health_port: u16,
    /// Port of the internal metrics server, collected by Fly (`[metrics]` in `fly.toml`)
    pub metrics_port: u16,
    /// Whether to allow privileged ports (< 1024)
    pub allow_privileged_ports: bool,
    /// Listen on all interfaces (on Fly) instead of localhost only
    /// (`METRICS_BIND_ALL_INTERFACES`)
    pub bind_all_interfaces: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            health_port: 8080,
            metrics_port: 9091,
            allow_privileged_ports: false,
            bind_all_interfaces: false,
        }
    }
}

impl ServerConfig {
    /// Validate server configuration
    pub fn validate(&self) -> AppResult<()> {
        if !self.allow_privileged_ports {
            if self.health_port < 1024 {
                return Err(AppError::Config(format!(
                    "Health port {} is privileged. Set allow_privileged_ports=true or use port >= 1024",
                    self.health_port
                )));
            }
            if self.metrics_port < 1024 {
                return Err(AppError::Config(format!(
                    "Metrics port {} is privileged. Set allow_privileged_ports=true or use port >= 1024",
                    self.metrics_port
                )));
            }
        }

        if self.health_port == self.metrics_port {
            return Err(AppError::Config(
                "Health port and metrics port cannot be the same".to_string(),
            ));
        }

        Ok(())
    }
}

/// The doors other than Telegram (an MCP server, later an HTTP API):
/// `specs/tasks/engine-api.md`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiConfig {
    /// Telegram ids allowed to create tokens during the beta (`API_BETA_USERS`, separated by
    /// commas or spaces); empty: nobody.
    pub beta_users: Vec<i64>,
    /// The Fly app's name (`FLY_APP_NAME`, set by Fly): production or staging tokens, and the
    /// public address.
    pub app_name: Option<String>,
    /// The sign-in with Telegram of the OAuth door (`specs/tasks/oauth.md`); `None`: no OAuth.
    pub telegram_login: Option<TelegramLoginConfig>,
    /// The mobile apps allowed to open our sign-in's return address.
    pub app_links: AppLinksConfig,
}

/// The mobile apps that may open `/app/callback` (`specs/tasks/mobile-app.md`, M4): what the
/// Universal Links and App Links files name. Empty: the files answer 404.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppLinksConfig {
    /// `APP_APPLE_IDS`: the iOS apps as `TEAMID.bundle.id`, separated by commas or spaces.
    pub apple_app_ids: Vec<String>,
    /// `APP_ANDROID_PACKAGE`: the Android app's package name.
    pub android_package: Option<String>,
    /// `APP_ANDROID_CERT_SHA256`: the SHA-256 fingerprints of its signing certificates
    /// (`AB:CD:…`, 32 bytes), separated by commas or spaces.
    pub android_cert_sha256: Vec<String>,
}

impl AppLinksConfig {
    fn from_values(
        apple: Option<String>,
        package: Option<String>,
        certs: Option<String>,
    ) -> AppResult<Self> {
        let list = |value: Option<String>| -> Vec<String> {
            value
                .unwrap_or_default()
                .split([',', ' '])
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect()
        };
        let refused = |name: &str, value: &str| {
            AppError::Config(format!("{name}: \"{value}\" is not in the expected form"))
        };
        let apple_app_ids = list(apple);
        for id in &apple_app_ids {
            let well_formed = id.split_once('.').is_some_and(|(team, bundle)| {
                team.len() == 10
                    && team
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                    && !bundle.is_empty()
                    && bundle
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            });
            if !well_formed {
                return Err(refused("APP_APPLE_IDS", id));
            }
        }
        let android_package = package.map(|package| package.trim().to_string());
        if let Some(package) = &android_package {
            // Android's rule: two segments at least, each a letter then letters, digits or `_`
            let well_formed = package.contains('.')
                && package.split('.').all(|segment| {
                    segment
                        .bytes()
                        .next()
                        .is_some_and(|b| b.is_ascii_alphabetic())
                        && segment
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                });
            if !well_formed {
                return Err(refused("APP_ANDROID_PACKAGE", package));
            }
        }
        let android_cert_sha256: Vec<String> = list(certs)
            .into_iter()
            .map(|cert| cert.to_ascii_uppercase())
            .collect();
        for cert in &android_cert_sha256 {
            let parts: Vec<&str> = cert.split(':').collect();
            let well_formed = parts.len() == 32
                && parts.iter().all(|part| {
                    part.len() == 2
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
                });
            if !well_formed {
                return Err(refused("APP_ANDROID_CERT_SHA256", cert));
            }
        }
        if android_package.is_some() != !android_cert_sha256.is_empty() {
            return Err(AppError::Config(
                "APP_ANDROID_PACKAGE and APP_ANDROID_CERT_SHA256 go together: set both or neither"
                    .to_string(),
            ));
        }
        Ok(Self {
            apple_app_ids,
            android_package,
            android_cert_sha256,
        })
    }
}

/// The bot's "Log In With Telegram" client, as BotFather shows it (mini app, the bot, Login
/// Widget): `TELEGRAM_LOGIN_CLIENT_ID` and `TELEGRAM_LOGIN_SECRET`, both or neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramLoginConfig {
    pub client_id: String,
    pub secret: crate::secret::SecretString,
}

/// Unified application configuration
#[derive(Debug, Clone, Default)]
pub struct AppConfig {
    /// Bot configuration
    pub bot: BotConfig,
    /// Database configuration
    pub database: DatabaseConfig,
    /// Server configuration
    pub server: ServerConfig,
    /// Ingredient extraction (Gemini client) configuration
    pub extraction: ExtractionConfig,
    /// The doors other than Telegram
    pub api: ApiConfig,
}

impl AppConfig {
    /// Loads the configuration from environment variables (read once, in `main`).
    pub fn from_env() -> AppResult<Self> {
        Self::from_lookup(|name| env::var(name).ok())
    }

    /// Loads the configuration from `lookup`, which returns the value of a variable if set.
    /// Tests pass a map instead of mutating the process environment.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> AppResult<Self> {
        let defaults = Self::default();
        let get = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
        let required = |name: &str| {
            get(name)
                .ok_or_else(|| AppError::Config(format!("{name} environment variable is required")))
        };
        let flag =
            |name: &str| get(name).is_some_and(|value| value.trim().eq_ignore_ascii_case("true"));

        Ok(Self {
            bot: BotConfig {
                token: required("TELEGRAM_BOT_TOKEN")?,
                http_timeout_secs: number(
                    get("HTTP_CLIENT_TIMEOUT_SECS"),
                    "HTTP_CLIENT_TIMEOUT_SECS",
                )?
                .unwrap_or(defaults.bot.http_timeout_secs),
                deduplication_ttl_secs: number(
                    get("REQUEST_DEDUPLICATION_TTL_SECS"),
                    "REQUEST_DEDUPLICATION_TTL_SECS",
                )?
                .unwrap_or(defaults.bot.deduplication_ttl_secs),
            },
            database: DatabaseConfig {
                url: required("DATABASE_URL")?,
                max_connections: number(
                    get("DATABASE_MAX_CONNECTIONS"),
                    "DATABASE_MAX_CONNECTIONS",
                )?
                .unwrap_or(defaults.database.max_connections),
                min_connections: number(
                    get("DATABASE_MIN_CONNECTIONS"),
                    "DATABASE_MIN_CONNECTIONS",
                )?
                .unwrap_or(defaults.database.min_connections),
                connect_timeout_secs: number(
                    get("DATABASE_CONNECT_TIMEOUT_SECS"),
                    "DATABASE_CONNECT_TIMEOUT_SECS",
                )?
                .unwrap_or(defaults.database.connect_timeout_secs),
                ..DatabaseConfig::default()
            },
            server: ServerConfig {
                health_port: number(get("HEALTH_PORT"), "HEALTH_PORT")?
                    .unwrap_or(defaults.server.health_port),
                metrics_port: number(get("METRICS_PORT"), "METRICS_PORT")?
                    .unwrap_or(defaults.server.metrics_port),
                allow_privileged_ports: flag("ALLOW_PRIVILEGED_PORTS"),
                bind_all_interfaces: flag("METRICS_BIND_ALL_INTERFACES"),
            },
            extraction: ExtractionConfig::from_lookup(&lookup)?,
            api: ApiConfig {
                beta_users: telegram_ids(get("API_BETA_USERS"), "API_BETA_USERS")?,
                app_name: get("FLY_APP_NAME").map(|name| name.trim().to_string()),
                telegram_login: match (
                    get("TELEGRAM_LOGIN_CLIENT_ID"),
                    get("TELEGRAM_LOGIN_SECRET"),
                ) {
                    (Some(client_id), Some(secret)) => Some(TelegramLoginConfig {
                        client_id: client_id.trim().to_string(),
                        secret: crate::secret::SecretString::new(secret.trim()),
                    }),
                    (None, None) => None,
                    _ => {
                        return Err(AppError::Config(
                            "TELEGRAM_LOGIN_CLIENT_ID and TELEGRAM_LOGIN_SECRET go together: set both or neither"
                                .to_string(),
                        ));
                    }
                },
                app_links: AppLinksConfig::from_values(
                    get("APP_APPLE_IDS"),
                    get("APP_ANDROID_PACKAGE"),
                    get("APP_ANDROID_CERT_SHA256"),
                )?,
            },
        })
    }

    /// Validate all configuration sections
    pub fn validate(&self) -> AppResult<()> {
        self.bot.validate()?;
        self.database.validate()?;
        self.server.validate()?;
        self.extraction.validate()?;
        Ok(())
    }

    /// Get a summary of the current configuration for logging
    pub fn summary(&self) -> String {
        format!(
            "Configuration: bot_token=[REDACTED], db_url=[REDACTED], health_port={}, metrics_port={}, gemini_model={}",
            self.server.health_port, self.server.metrics_port, self.extraction.gemini.model
        )
    }
}

/// Telegram ids from a variable, separated by commas or spaces; none when it is not set.
fn telegram_ids(value: Option<String>, name: &str) -> AppResult<Vec<i64>> {
    value
        .unwrap_or_default()
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|id| !id.is_empty())
        .map(|id| {
            id.parse::<i64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or_else(|| AppError::Config(format!("{name} must be Telegram ids")))
        })
        .collect()
}

/// A number from a variable, `None` when it is not set.
fn number<T: std::str::FromStr>(value: Option<String>, name: &str) -> AppResult<Option<T>> {
    value
        .map(|value| {
            value
                .trim()
                .parse()
                .map_err(|_| AppError::Config(format!("{name} must be a valid number")))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_validation() {
        let config = AppConfig::default();
        // Note: Default config may not be fully valid due to empty tokens/URLs
        // This test mainly checks that validation doesn't panic
        let _ = config.validate(); // We don't assert success since defaults may be invalid
    }

    #[test]
    fn test_bot_config_validation() {
        let mut config = BotConfig::default();

        // Invalid: empty token
        assert!(config.validate().is_err());

        // Invalid: malformed token
        config.token = "invalid-token".to_string();
        assert!(config.validate().is_err());

        // Invalid: short token
        config.token = "123:short".to_string();
        assert!(config.validate().is_err());

        // Valid token format
        config.token = "123456789:AAFakeTokenForTestingPurposes1234567890".to_string();
        assert!(config.validate().is_ok());

        // Invalid: zero timeout
        config.http_timeout_secs = 0;
        assert!(config.validate().is_err());
        config.http_timeout_secs = 30;

        // Invalid: zero deduplication TTL
        config.deduplication_ttl_secs = 0;
        assert!(config.validate().is_err());
        config.deduplication_ttl_secs = 300;

        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_database_config_validation() {
        let mut config = DatabaseConfig::default();

        // Invalid: empty URL
        assert!(config.validate().is_err());

        // Invalid: wrong protocol
        config.url = "mysql://user:pass@localhost/db".to_string();
        assert!(config.validate().is_err());

        // Invalid: missing auth
        config.url = "postgresql://localhost/db".to_string();
        assert!(config.validate().is_err());

        // Valid URL
        config.url = "postgresql://user:pass@localhost:5432/db".to_string();
        assert!(config.validate().is_ok());

        // Invalid: zero max connections
        config.max_connections = 0;
        assert!(config.validate().is_err());
        config.max_connections = 10;

        // Invalid: min > max connections
        config.min_connections = 15;
        assert!(config.validate().is_err());
        config.min_connections = 1;

        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_server_config_validation() {
        let mut config = ServerConfig::default();

        // Valid default config
        assert!(config.validate().is_ok());

        // Invalid: same ports
        config.health_port = 8080;
        config.metrics_port = 8080;
        assert!(config.validate().is_err());
        config.metrics_port = 9090;

        // Invalid: privileged ports without permission
        config.health_port = 80;
        assert!(config.validate().is_err());

        // Valid: privileged ports with permission
        config.allow_privileged_ports = true;
        assert!(config.validate().is_ok());
    }

    const TOKEN: &str = "123456789:AAFakeTokenForTestingPurposes1234567890";

    fn load(vars: &[(&str, &str)]) -> AppResult<AppConfig> {
        let vars: std::collections::HashMap<String, String> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        AppConfig::from_lookup(|name| vars.get(name).cloned())
    }

    /// What production sets (`fly.toml` and the Fly secrets): it loads and validates.
    #[test]
    fn production_like_configuration_is_valid() -> AppResult<()> {
        let config = load(&[
            ("TELEGRAM_BOT_TOKEN", TOKEN),
            (
                "DATABASE_URL",
                "postgres://user:pass@db.internal:5432/app?sslmode=disable",
            ),
            ("GEMINI_API_KEY", "key"),
            ("HEALTH_PORT", "8080"),
            ("METRICS_PORT", "9091"),
            ("METRICS_BIND_ALL_INTERFACES", "true"),
        ])?;
        config.validate()?;
        assert_eq!(config.bot.http_timeout_secs, 30);
        assert_eq!(config.bot.deduplication_ttl_secs, 300);
        assert!(config.server.bind_all_interfaces);
        assert!(!config.summary().contains(TOKEN));
        Ok(())
    }

    /// The apps allowed to open the sign-in's return address: well formed, Android's two together.
    #[test]
    fn the_app_links_are_read_and_checked() -> AppResult<()> {
        let cert = ["ab"; 32].join(":");
        let links = AppLinksConfig::from_values(
            Some("ABCDE12345.com.justingredients.app, ABCDE12345.com.justingredients.beta".into()),
            Some("com.justingredients.app".into()),
            Some(cert.clone()),
        )?;
        assert_eq!(links.apple_app_ids.len(), 2);
        assert_eq!(links.android_cert_sha256, [cert.to_ascii_uppercase()]);
        assert_eq!(
            AppLinksConfig::from_values(None, None, None)?,
            AppLinksConfig::default()
        );
        for (apple, package, certs) in [
            (Some("abcde12345.com.x"), None, None),
            (Some("ABCDE12345"), None, None),
            (None, Some("com.x"), None),
            (None, None, Some(cert.as_str())),
            (None, Some("com x"), Some(cert.as_str())),
            (None, Some("com.x"), Some("AB:CD")),
            (None, Some("com..x"), Some(cert.as_str())),
            (None, Some("1com.x"), Some(cert.as_str())),
            (None, Some("com._x"), Some(cert.as_str())),
        ] {
            assert!(
                AppLinksConfig::from_values(
                    apple.map(str::to_string),
                    package.map(str::to_string),
                    certs.map(str::to_string)
                )
                .is_err(),
                "{apple:?} {package:?} {certs:?}"
            );
        }
        Ok(())
    }

    /// The beta list and the app name of the other doors.
    #[test]
    fn the_api_beta_list_and_app_name_are_read() -> AppResult<()> {
        let base = [
            ("TELEGRAM_BOT_TOKEN", TOKEN),
            ("DATABASE_URL", "postgres://user:pass@localhost/app"),
            ("GEMINI_API_KEY", "key"),
        ];
        let without = load(&base)?;
        assert_eq!(without.api, ApiConfig::default(), "nobody, no app name");

        let mut vars = base.to_vec();
        vars.push(("API_BETA_USERS", " 123, 456 789,"));
        vars.push(("FLY_APP_NAME", "just-ingredients-staging"));
        let with = load(&vars)?;
        assert_eq!(with.api.beta_users, [123, 456, 789]);
        assert_eq!(
            with.api.app_name.as_deref(),
            Some("just-ingredients-staging")
        );

        for refused in ["abc", "12,x", "-5", "0"] {
            let mut vars = base.to_vec();
            vars.push(("API_BETA_USERS", refused));
            assert!(load(&vars).is_err(), "{refused}");
        }
        Ok(())
    }

    /// The Telegram login: both variables or neither; the secret is never printed.
    #[test]
    fn the_telegram_login_needs_its_id_and_secret() -> AppResult<()> {
        let base = [
            ("TELEGRAM_BOT_TOKEN", TOKEN),
            ("DATABASE_URL", "postgres://user:pass@localhost/app"),
        ];
        assert_eq!(load(&base)?.api.telegram_login, None);

        let mut vars = base.to_vec();
        vars.push(("TELEGRAM_LOGIN_CLIENT_ID", " 123456 "));
        vars.push(("TELEGRAM_LOGIN_SECRET", "s3cr3t-value"));
        let login = load(&vars)?.api.telegram_login;
        assert_eq!(
            login.as_ref().map(|login| login.client_id.as_str()),
            Some("123456")
        );
        assert_eq!(
            login.as_ref().map(|login| login.secret.expose()),
            Some("s3cr3t-value")
        );
        assert!(!format!("{login:?}").contains("s3cr3t"));

        for alone in ["TELEGRAM_LOGIN_CLIENT_ID", "TELEGRAM_LOGIN_SECRET"] {
            let mut vars = base.to_vec();
            vars.push((alone, "x"));
            assert!(load(&vars).is_err(), "{alone} alone");
        }
        Ok(())
    }

    /// Each variable fills its field (IMP-016: settings were read but not applied).
    #[test]
    fn each_variable_sets_its_field() -> AppResult<()> {
        let config = load(&[
            ("TELEGRAM_BOT_TOKEN", TOKEN),
            ("DATABASE_URL", "postgres://user:pass@localhost/db"),
            ("HTTP_CLIENT_TIMEOUT_SECS", "45"),
            ("REQUEST_DEDUPLICATION_TTL_SECS", " 120 "),
            ("DATABASE_MAX_CONNECTIONS", "7"),
            ("DATABASE_MIN_CONNECTIONS", "2"),
            ("DATABASE_CONNECT_TIMEOUT_SECS", "12"),
            ("HEALTH_PORT", "8081"),
            ("METRICS_PORT", "9092"),
            ("ALLOW_PRIVILEGED_PORTS", "TRUE"),
            ("METRICS_BIND_ALL_INTERFACES", "false"),
        ])?;
        assert_eq!(config.bot.token, TOKEN);
        assert_eq!(config.bot.http_timeout_secs, 45);
        assert_eq!(config.bot.deduplication_ttl_secs, 120);
        assert_eq!(config.database.max_connections, 7);
        assert_eq!(config.database.min_connections, 2);
        assert_eq!(config.database.connect_timeout_secs, 12);
        assert_eq!(config.server.health_port, 8081);
        assert_eq!(config.server.metrics_port, 9092);
        assert!(config.server.allow_privileged_ports);
        assert!(!config.server.bind_all_interfaces);
        Ok(())
    }

    #[test]
    fn missing_or_unreadable_variables_are_refused() {
        assert!(
            load(&[("DATABASE_URL", "postgres://u:p@h/d")]).is_err(),
            "no token"
        );
        assert!(
            load(&[("TELEGRAM_BOT_TOKEN", TOKEN)]).is_err(),
            "no database"
        );
        assert!(
            load(&[
                ("TELEGRAM_BOT_TOKEN", "  "),
                ("DATABASE_URL", "postgres://u:p@h/d")
            ])
            .is_err()
        );
        for name in [
            "HTTP_CLIENT_TIMEOUT_SECS",
            "REQUEST_DEDUPLICATION_TTL_SECS",
            "HEALTH_PORT",
        ] {
            let loaded = load(&[
                ("TELEGRAM_BOT_TOKEN", TOKEN),
                ("DATABASE_URL", "postgres://u:p@h/d"),
                (name, "soon"),
            ]);
            assert!(loaded.is_err(), "{name}");
        }
    }
}
