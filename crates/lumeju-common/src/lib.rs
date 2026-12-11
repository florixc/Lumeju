//! lumeju-common: configurazione e palette condivise da tutti i programmi lumeju-*.
//!
//! Regola di lettura (come i CSS, l'ultimo vince):
//!   1. valori predefiniti nel codice
//!   2. ~/.config/lumeju/lumeju-common.conf
//!   3. ~/.config/lumeju/lumeju-<programma>.conf

pub mod config;
pub mod i18n;
pub mod palette;
pub mod quick;
