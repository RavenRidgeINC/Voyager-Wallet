//! Pages and their place in the address bar. An address, a name or an amount never goes in there.
//! Sheets have no place of their own. They belong to the page below them.
use voyager_core::SAMPLE_ACCOUNTS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    Home,
    Account(u32),
    Add,
    NewWallet,
    Sample,
    /// The sample accounts are numbered from one.
    SampleAccount(u32),
    Send,
    Review,
}

impl Route {
    pub fn parse(hash: &str) -> Option<Self> {
        let path = hash.strip_prefix("#/").unwrap_or(hash);
        let parts: Vec<_> = path.split('/').collect();
        Some(match parts.as_slice() {
            [""] => Self::Home,
            ["account", id] => Self::Account(number(id)?),
            ["add"] => Self::Add,
            ["new-wallet"] => Self::NewWallet,
            ["sample"] => Self::Sample,
            ["sample", "account", id] => {
                Self::SampleAccount(number(id).filter(|id| *id as usize <= SAMPLE_ACCOUNTS.len())?)
            }
            ["sample", "send"] => Self::Send,
            ["sample", "review"] => Self::Review,
            _ => return None,
        })
    }

    pub fn hash(self) -> String {
        match self {
            Self::Home => "#/".into(),
            Self::Account(id) => format!("#/account/{id}"),
            Self::Add => "#/add".into(),
            Self::NewWallet => "#/new-wallet".into(),
            Self::Sample => "#/sample".into(),
            Self::SampleAccount(id) => format!("#/sample/account/{id}"),
            Self::Send => "#/sample/send".into(),
            Self::Review => "#/sample/review".into(),
        }
    }

    /// Where Back leads if this page was opened directly.
    pub fn parent(self) -> Self {
        match self {
            Self::Review => Self::Send,
            Self::SampleAccount(_) | Self::Send => Self::Sample,
            _ => Self::Home,
        }
    }

    /// How far in a page is. A page further in comes from the right, and leaves to the right again.
    pub fn rank(self) -> u8 {
        match self {
            Self::Home => 0,
            Self::Account(_) | Self::Add | Self::NewWallet | Self::Sample => 1,
            Self::SampleAccount(_) => 2,
            Self::Send => 3,
            Self::Review => 4,
        }
    }

    /// Whether this is the list that has a row for that account.
    pub fn lists(self, account: Self) -> bool {
        self.top() && account.account().is_some() && self.sample() == account.sample()
    }

    /// Part of the sample wallet, where nothing is real.
    pub fn sample(self) -> bool {
        matches!(
            self,
            Self::Sample | Self::SampleAccount(_) | Self::Send | Self::Review
        )
    }

    /// The page of an account in the same wallet.
    pub fn sibling(self, id: u32) -> Self {
        if self.sample() {
            Self::SampleAccount(id)
        } else {
            Self::Account(id)
        }
    }

    /// The account this page is about.
    pub fn account(self) -> Option<u32> {
        match self {
            Self::Account(id) | Self::SampleAccount(id) => Some(id),
            _ => None,
        }
    }

    /// Somebody may be typing here, so nothing in the background redraws it.
    pub fn form(self) -> bool {
        matches!(self, Self::Add | Self::NewWallet | Self::Send)
    }

    /// The two pages with a list of accounts.
    pub fn top(self) -> bool {
        matches!(self, Self::Home | Self::Sample)
    }

    /// For the browser tab and its history, so it names the page and not the account.
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Voyager Wallet",
            Self::Account(_) => "Account, Voyager Wallet",
            Self::Add => "Add account, Voyager Wallet",
            Self::NewWallet => "New wallet, Voyager Wallet",
            Self::Sample => "Sample wallet, Voyager Wallet",
            Self::SampleAccount(_) => "Sample account, Voyager Wallet",
            Self::Send => "Send in the sample wallet, Voyager Wallet",
            Self::Review => "Review in the sample wallet, Voyager Wallet",
        }
    }
}

/// Only the way `hash` writes it, so one page has one link.
fn number(text: &str) -> Option<u32> {
    text.parse()
        .ok()
        .filter(|id: &u32| *id > 0 && id.to_string() == text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_survives_a_reload() {
        for route in [
            Route::Home,
            Route::Account(7),
            Route::Add,
            Route::NewWallet,
            Route::Sample,
            Route::SampleAccount(6),
            Route::Send,
            Route::Review,
        ] {
            assert_eq!(Route::parse(&route.hash()), Some(route));
            assert_eq!(
                route.parent().sample(),
                route.sample() && route != Route::Sample
            );
        }
        assert_eq!(Route::parse(""), Some(Route::Home));
    }

    #[test]
    fn pages_know_which_one_is_further_in() {
        // The ways through the app, each step further in.
        for way in [
            &[Route::Home, Route::Add][..],
            &[Route::Home, Route::NewWallet],
            &[Route::Home, Route::Account(3)],
            &[
                Route::Home,
                Route::Sample,
                Route::SampleAccount(2),
                Route::Send,
                Route::Review,
            ],
        ] {
            assert!(way.is_sorted_by_key(|route| route.rank()));
        }
        assert!(
            Route::Home.lists(Route::Account(1)) && Route::Sample.lists(Route::SampleAccount(1))
        );
        assert!(!Route::Home.lists(Route::SampleAccount(1)) && !Route::Home.lists(Route::Add));
    }

    #[test]
    fn unknown_links_lead_nowhere() {
        for hash in [
            "#/account",
            "#/account/",
            "#/account/0",
            "#/account/01",
            "#/account/-1",
            "#/account/4294967296",
            "#/account/<b>",
            "#/sample/account/0",
            "#/sample/account/7",
            "#/0x00000000000000000000000000000000000a11ce",
            "#/add/",
            "#/new-wallet/1",
        ] {
            assert_eq!(Route::parse(hash), None, "{hash}");
        }
    }
}
