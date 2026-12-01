use anyhow::{Result, bail};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSAlertStyle};
use objc2_foundation::NSString;

#[derive(Debug, Clone, Default)]
pub enum AlertStyle {
    #[default]
    Informational,
    // Warning,
    Critical,
}

#[derive(Debug, Clone)]
pub struct AlertOpts<'a> {
    pub message_text: &'a str,
    pub informative_text: &'a str,
    pub alert_style: AlertStyle,
}

pub fn ns_create_alert(opts: AlertOpts) -> Result<()> {
    let Some(mtm) = MainThreadMarker::new() else {
        bail!("Native macOS APIs can only be called from the main thread.")
    };

    let alert = NSAlert::new(mtm);

    let message_text = NSString::from_str(opts.message_text);
    alert.setMessageText(&message_text);

    let informative_text = NSString::from_str(opts.informative_text);
    alert.setInformativeText(&informative_text);

    alert.addButtonWithTitle(&NSString::from_str("OK"));
    alert.setAlertStyle(match opts.alert_style {
        AlertStyle::Informational => NSAlertStyle::Informational,
        // AlertStyle::Warning => NSAlertStyle::Warning,
        AlertStyle::Critical => NSAlertStyle::Critical,
    });

    alert.runModal();

    Ok(())
}
