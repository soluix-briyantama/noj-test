//! Browser driver port and its CDP, WebDriver and fake adapters.

pub mod agent;
pub mod cdp;
pub mod detect;
#[cfg(feature = "fake")]
pub mod fake;
pub mod launch;
pub(crate) mod loopback_http;
pub mod port;
pub mod recorder;
pub mod video;
pub mod webdriver;

use std::sync::Arc;

use noj_core::{BrowserKind, DriverError, Profile};

use crate::detect::{DetectEnv, DetectedBrowser};
use crate::port::BrowserDriver;

/// Launches a browser driver (`WebDriver` for Firefox/Safari, CDP for Chromium-family).
pub async fn launch_browser_driver(
    browser: &DetectedBrowser,
    profile: &Profile,
    env: &DetectEnv,
    test_id_attribute: String,
) -> Result<Arc<dyn BrowserDriver>, DriverError> {
    if matches!(browser.kind, BrowserKind::Firefox | BrowserKind::Safari) {
        #[cfg(feature = "webdriver")]
        {
            let wd = webdriver::WebDriverDriver::launch(browser.kind, profile, test_id_attribute)
                .await?;
            return Ok(Arc::new(wd));
        }
        #[cfg(not(feature = "webdriver"))]
        {
            return Err(DriverError::Unsupported(format!(
                "{:?} requires the `webdriver` feature on `noj-driver`",
                browser.kind
            )));
        }
    }
    let process = launch::BrowserProcess::launch(browser, profile, env)
        .await
        .map_err(|e| DriverError::Protocol(e.to_string()))?;
    let driver = cdp::CdpDriver::connect_launched(
        process,
        test_id_attribute,
        cdp::Emulation::from_profile(profile),
    )
    .await
    .map_err(|e| DriverError::Protocol(e.to_string()))?;
    Ok(Arc::new(driver))
}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_links() {}
}
