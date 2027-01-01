//! The sample application must never resolve the normal application's profile.
use rusqlite::Connection;
use tauri::utils::config::Config;

pub(crate) const DEV_ID: &str = "com.theandreyzakharov.offersteps.dev";
const DEV_NAME: &str = "OfferSteps DEV";
const DEV_WEBVIEW: [u8; 16] = [
    69, 204, 139, 230, 183, 209, 68, 102, 155, 182, 19, 135, 101, 34, 207, 88,
];
pub(crate) const DEV_MARKER: i32 = 0x4f534456; // OSDV

// Reject the legacy profile alias too, so it cannot override profile isolation.
#[allow(deprecated)]
fn check_config(config: &Config, demo: bool) -> Result<(), &'static str> {
    let is_dev = config.identifier == DEV_ID;
    if demo != is_dev {
        return Err("OfferSteps build feature and bundle identifier do not match");
    }
    if demo {
        let [window] = config.app.windows.as_slice() else {
            return Err("DEV requires one isolated window");
        };
        if config.product_name.as_deref() != Some(DEV_NAME) {
            return Err("DEV requires the dedicated product name");
        }
        if window.label != "main" || window.title != DEV_NAME {
            return Err("DEV requires its dedicated main window");
        }
        if config.app.app_directories_override.is_some() || window.data_directory.is_some() {
            return Err("DEV data directories must not be overridden");
        }
        if window.profile_identifier != Some(DEV_WEBVIEW)
            || window.data_store_identifier.is_some()
            || window.incognito
        {
            return Err("DEV requires its own persistent WebView profile");
        }
    } else if config.app.windows.iter().any(|w| {
        w.profile_identifier == Some(DEV_WEBVIEW) || w.data_store_identifier == Some(DEV_WEBVIEW)
    }) {
        return Err("A regular build must not use the DEV WebView profile");
    }
    Ok(())
}

// Tauri's generated context currently emits a Vec<u8> for a JSON
// profileIdentifier, while WindowConfig requires [u8; 16]. Install the
// fixed typed identifier before any runtime, windows or data paths exist.
#[allow(deprecated)]
fn prepare(config: &mut Config, demo: bool) -> Result<(), &'static str> {
    if demo {
        if config.identifier != DEV_ID {
            return Err("OfferSteps build feature and bundle identifier do not match");
        }
        let [window] = config.app.windows.as_mut_slice() else {
            return Err("DEV requires one isolated window");
        };
        if window.profile_identifier.is_some() || window.data_store_identifier.is_some() {
            return Err("DEV WebView identity must not be overridden");
        }
        window.profile_identifier = Some(DEV_WEBVIEW);
    }
    check_config(config, demo)
}

// Tauri codegen discards bundler-only MacConfig from the runtime context.
// The package verifier checks LSMinimumSystemVersion; this separate host check
// protects direct executable launches on systems without persistent WKWebView
// profiles, even if the OS did not enforce that bundle metadata.
#[cfg(any(test, all(feature = "demo", target_os = "macos")))]
fn supports_persistent_profile(version: &str) -> bool {
    version
        .trim()
        .split('.')
        .next()
        .and_then(|major| major.parse::<u32>().ok())
        .is_some_and(|major| major >= 14)
}

#[cfg(all(feature = "demo", target_os = "macos"))]
fn check_host() -> Result<(), &'static str> {
    let result = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .map_err(|_| "Cannot verify macOS version for DEV")?;
    if !result.status.success() {
        return Err("Cannot verify macOS version for DEV");
    }
    let version =
        std::str::from_utf8(&result.stdout).map_err(|_| "Cannot verify macOS version for DEV")?;
    if !supports_persistent_profile(version) {
        return Err("OfferSteps DEV requires macOS 14 or later");
    }
    Ok(())
}

pub(crate) fn configure(config: &mut Config) -> Result<(), &'static str> {
    if cfg!(feature = "demo") && !cfg!(target_os = "macos") {
        return Err("OfferSteps DEV supports macOS");
    }
    #[cfg(all(feature = "demo", target_os = "macos"))]
    check_host()?;
    prepare(config, cfg!(feature = "demo"))
}

pub(crate) fn marker(db: &Connection) -> rusqlite::Result<i32> {
    db.pragma_query_value(None, "application_id", |r| r.get(0))
}

pub(crate) fn check_database(db: &Connection) -> crate::storage::Result<()> {
    let value = marker(db)?;
    #[cfg(feature = "demo")]
    {
        if value == DEV_MARKER {
            return Ok(());
        }
        // An old or copied populated database without the DEV identity is
        // never migrated or overwritten by the sample application.
        let fresh: bool = db.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*')",
            [],
            |r| r.get(0),
        )?;
        let version: u32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if value == 0 {
            if fresh && version == 0 {
                return Ok(());
            }
            if version as usize == crate::MIGRATIONS.len() {
                let expected = Connection::open_in_memory()?;
                for sql in crate::MIGRATIONS {
                    expected.execute_batch(sql)?;
                }
                if crate::backups::schema(&expected)? == crate::backups::schema(db)?
                    && empty_records(db)?
                {
                    return Ok(());
                }
            }
        }
    }
    #[cfg(not(feature = "demo"))]
    if value == 0 {
        return Ok(());
    }
    Err("This database belongs to a different OfferSteps profile".into())
}

/// Used after migrations or to recover an interrupted first launch.
#[cfg(feature = "demo")]
pub(crate) fn empty_records(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM applications)
        AND NOT EXISTS(SELECT 1 FROM events)
        AND NOT EXISTS(SELECT 1 FROM stage_versions)
        AND NOT EXISTS(SELECT 1 FROM company_profiles)
        AND NOT EXISTS(SELECT 1 FROM offers)
        AND NOT EXISTS(SELECT 1 FROM reminders)
        AND NOT EXISTS(SELECT 1 FROM custom_statuses)
        AND NOT EXISTS(SELECT 1 FROM resume_profiles)
        AND NOT EXISTS(SELECT 1 FROM resume_versions)",
        [],
        |r| r.get(0),
    )
}

/// Only compare identifiers, never open the other installation's files.
pub(crate) fn compatible_snapshots(
    live: &Connection,
    snapshot: &Connection,
) -> rusqlite::Result<bool> {
    let live_id = marker(live)?;
    Ok(matches!(live_id, 0 | DEV_MARKER) && live_id == marker(snapshot)?)
}

#[tauri::command]
pub fn app_mode() -> &'static str {
    if cfg!(feature = "demo") {
        "demo"
    } else {
        "production"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_identity_and_webview_configuration_are_both_required() {
        let mut prod: Config = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let mut demo: Config =
            serde_json::from_str(include_str!("../tauri.demo.conf.json")).unwrap();
        assert_eq!(
            demo.bundle.macos.minimum_system_version.as_deref(),
            Some("14.0")
        );
        // The runtime generator drops this packaging metadata. Identity and
        // actual OS support, not that generated default, control startup.
        demo.bundle.macos = Default::default();
        assert!(prepare(&mut prod, false).is_ok());
        assert!(prod.app.windows[0].profile_identifier.is_none());
        assert!(prepare(&mut prod, true).is_err());
        assert!(prepare(&mut demo, false).is_err());
        assert!(check_config(&demo, true).is_err());
        let mut overridden = demo.clone();
        overridden.app.app_directories_override = Some(
            tauri::utils::config::AppDirectoriesOverride::Root("/not-the-demo-profile".into()),
        );
        assert!(prepare(&mut overridden, true).is_err());
        let mut spoofed = demo.clone();
        spoofed.app.windows[0].profile_identifier = Some([0; 16]);
        assert!(prepare(&mut spoofed, true).is_err());
        assert!(prepare(&mut demo, true).is_ok());
        assert_eq!(demo.app.windows[0].profile_identifier, Some(DEV_WEBVIEW));
        assert!(check_config(&demo, true).is_ok());
        assert!(check_config(&demo, false).is_err());
        prod.identifier.push_str(".qa");
        assert!(prepare(&mut prod, false).is_ok());
        prod.app.windows[0].profile_identifier = Some(DEV_WEBVIEW);
        assert!(prepare(&mut prod, false).is_err());
        demo.app.windows[0].profile_identifier = None;
        assert!(check_config(&demo, true).is_err());
    }

    #[test]
    fn host_requires_macos_with_persistent_profiles() {
        for version in ["14.0", "15.7.1\n", "27.0.1"] {
            assert!(supports_persistent_profile(version));
        }
        for version in ["13.7.5", "10.15.7", "", "unknown"] {
            assert!(!supports_persistent_profile(version));
        }
    }

    #[cfg(all(feature = "demo", target_os = "macos"))]
    #[test]
    fn generated_demo_context_can_start_with_the_typed_profile() {
        let mut context = crate::generated_context();
        let configured_dev = option_env!("TAURI_CONFIG").is_some_and(|json| json.contains(DEV_ID));
        if configured_dev {
            // Exercise the actual tokenized config used by the signed binary;
            // no application, window or database is opened by this test.
            assert_eq!(context.config().identifier, DEV_ID);
            configure(context.config_mut()).unwrap();
            assert_eq!(
                context.config().app.windows[0].profile_identifier,
                Some(DEV_WEBVIEW)
            );
        } else {
            assert!(configure(context.config_mut()).is_err());
        }
    }

    #[test]
    fn snapshot_markers_separate_the_profiles() {
        let a = Connection::open_in_memory().unwrap();
        let b = Connection::open_in_memory().unwrap();
        assert!(compatible_snapshots(&a, &b).unwrap());
        a.pragma_update(None, "application_id", DEV_MARKER).unwrap();
        assert!(!compatible_snapshots(&a, &b).unwrap());
        assert!(!compatible_snapshots(&b, &a).unwrap());
        b.pragma_update(None, "application_id", DEV_MARKER).unwrap();
        assert!(compatible_snapshots(&a, &b).unwrap());
        assert_eq!(check_database(&a).is_ok(), cfg!(feature = "demo"));
    }
}
