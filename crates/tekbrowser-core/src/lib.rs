//! TekBrowser's logic, kept apart from the window so it can be tested without a screen.
//!
//! * [blocklist]: the tracker list and the host matcher.
//! * [proxy]: a small proxy on 127.0.0.1 that every page request goes through; it refuses listed trackers.
//! * [address]: what the address bar does with what you type (open a site or search).
//! * [store]: settings, bookmarks, history and downloads, saved as JSON files on this PC only.

pub mod address;
pub mod blocklist;
pub mod proxy;
pub mod store;

pub const NAME: &str = "TekBrowser";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB: &str = "https://github.com/Napistu69/TekBrowser";
pub const OVERSEER: &str = "https://overseer.ae";
