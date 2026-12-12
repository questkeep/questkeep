//! Store accounts: sign-in, sign-out and expired sign-ins.

use std::sync::{Arc, PoisonError};

use crate::auth::AccountStatus;
use crate::error::{CoreError, Result};
use crate::providers::ProviderInfo;

use super::{AccountWarning, Library, SyncTrigger};

impl Library {
    /// Every store's info, in the user's store order.
    pub fn provider_infos(&self) -> Vec<ProviderInfo> {
        let settings = self.settings();
        let mut infos = self
            .providers
            .infos(|id| settings.provider_config(id).clone());
        infos.sort_by_key(|p| settings.store_rank(&p.id));
        infos
    }

    fn account_provider(
        &self,
        provider_id: &str,
    ) -> Result<Arc<dyn crate::providers::LibraryProvider>> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        if provider.account().is_none() {
            return Err(CoreError::Invalid(format!(
                "{} has no account sign-in.",
                provider.name()
            )));
        }
        Ok(provider)
    }

    /// Sign-in state of every store that supports an account.
    pub fn account_statuses(&self) -> Vec<AccountStatus> {
        self.providers
            .iter()
            .filter_map(|p| p.account().map(|a| a.status()))
            .collect()
    }

    /// Accounts that were signed in and no longer are, unless dismissed. Also remembers the
    /// accounts signed in now (which ends a dismissal: a later expiry warns again).
    pub fn account_warnings(&self) -> Result<Vec<AccountWarning>> {
        let mut warnings = Vec::new();
        for status in self.account_statuses() {
            let known = self.db.known_account(&status.provider)?;
            if status.signed_in {
                self.expired_noted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&status.provider);
                let now = crate::db::KnownAccount {
                    display_name: status.display_name.clone(),
                    dismissed: false,
                };
                if known.as_ref() != Some(&now) {
                    self.db.set_known_account(&status.provider, &now)?;
                }
            } else if let Some(known) = known.filter(|k| !k.dismissed) {
                let first = self
                    .expired_noted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(status.provider.clone());
                if first {
                    let source = match self
                        .providers
                        .get(&status.provider)
                        .and_then(|p| p.plugin_id().map(str::to_string))
                    {
                        Some(plugin) => format!("plugin:{plugin}"),
                        None => format!("store:{}", status.provider),
                    };
                    tracing::warn!(
                        target: "activity",
                        source = source.as_str(),
                        kind = "signInExpired",
                        store = status.provider.as_str(),
                        "the sign-in to {} expired",
                        status.name
                    );
                }
                warnings.push(AccountWarning {
                    provider: status.provider,
                    name: status.name,
                    display_name: known.display_name,
                });
            }
        }
        Ok(warnings)
    }

    /// Hides the warning about a signed-out account until it was signed in again.
    pub fn dismiss_account_warning(&self, provider_id: &str) -> Result<()> {
        let mut known = self.db.known_account(provider_id)?.unwrap_or_default();
        known.dismissed = true;
        self.db.set_known_account(provider_id, &known)
    }

    /// The page the in-app login window opens for a provider, and how that window behaves.
    pub fn login(&self, provider_id: &str) -> Result<(String, crate::auth::LoginWindow)> {
        let provider = self.account_provider(provider_id)?;
        let account = provider.account().ok_or_else(|| {
            CoreError::Invalid(format!("{} has no account sign-in.", provider.name()))
        })?;
        Ok((account.login_url(), account.login_window()))
    }

    /// Completes a sign-in with a code (or, for GOG, the redirect URL) captured by the login
    /// window or pasted by the user, then scans the provider so owned games show up. A failing
    /// scan is logged, not an error: the account is connected either way.
    pub fn sign_in_with_code(&self, provider_id: &str, input: &str) -> Result<AccountStatus> {
        let provider = self.account_provider(provider_id)?;
        let Some(account) = provider.account() else {
            return Err(CoreError::UnknownProvider(provider_id.to_string()));
        };
        account.sign_in_with_code(input)?;
        // Metadata that needs the account was skipped or marked "none" while signed out.
        if let Err(err) = self.db.reset_metadata_checked(provider.id()) {
            tracing::warn!(%err, "could not reset metadata markers");
        }
        if let Err(err) = self.sync(provider_id, SyncTrigger::SignIn) {
            tracing::warn!(provider = provider_id, %err, "scan after sign-in failed");
        }
        Ok(account.status())
    }

    /// Forgets a provider's tokens. Games stay in the library; owned-only games are simply no
    /// longer refreshed by scans.
    pub fn sign_out(&self, provider_id: &str) -> Result<AccountStatus> {
        let provider = self.account_provider(provider_id)?;
        let Some(account) = provider.account() else {
            return Err(CoreError::UnknownProvider(provider_id.to_string()));
        };
        account.sign_out()?;
        // Signed out on purpose: no warning about it.
        if let Err(err) = self.db.forget_known_account(provider_id) {
            tracing::warn!(%err, "could not forget the account");
        }
        Ok(account.status())
    }
}
