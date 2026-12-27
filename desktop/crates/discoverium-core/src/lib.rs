//! Platform-independent core of Discoverium Desktop.
//!
//! A Rust rewrite of Discoverium (an Obtainium fork) for Windows, macOS and
//! Linux. Module map against upstream Dart sources:
//!
//! | Rust              | Upstream Dart                                          |
//! |-------------------|--------------------------------------------------------|
//! | [`version`]       | `services/version_service.dart`, `utils/version_normalization.dart` |
//! | [`target`]        | `services/apk_filter_service.dart` (ABI → OS/arch/package) |
//! | [`model`]         | `models/app.dart`                                      |
//! | [`catalog`]       | `providers/discoverium_repo.dart`                      |
//! | [`sources`]       | `app_sources/*.dart`, `providers/source_provider.dart` |

pub mod health;
pub mod view;
pub mod instance;
pub mod catalog;
pub mod icons;
pub mod tags;
pub mod installed;
pub mod service;
pub mod model;
pub mod sources;
pub mod target;
pub mod version;
pub mod winget;
pub mod packages;
