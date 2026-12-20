//! In-memory Login Core sessions. The account book remains the sole durable store.
use super::accounts::Account;
use std::time::Duration;
use xjtu_login_core::{
    service::Services, AccessPolicy, AccountContext, Answer, Challenge, Requester,
};

#[derive(Clone)]
pub(crate) struct CoreSession {
    pub(crate) ctx: AccountContext,
    pub(crate) policy: AccessPolicy,
    postgraduate: bool,
}

// Background reads may select the one degree the user explicitly chose.
// Never send an SMS, guess ambiguous identities, or answer other challenges.
fn answer(degree: &str, challenge: Challenge) -> Answer {
    let Challenge::ChooseIdentity(choices) = challenge else {
        return Answer::Cancel;
    };
    let label = match degree {
        "undergraduate" => "本科",
        "postgraduate" => "研究生",
        _ => return Answer::Cancel,
    };
    let mut matches = choices
        .iter()
        .enumerate()
        .filter(|(_, name)| name.contains(label));
    match (matches.next(), matches.next()) {
        (Some((index, _)), None) => Answer::Identity(index),
        _ => Answer::Cancel,
    }
}

impl CoreSession {
    pub(super) fn new(account: &Account) -> Result<Option<Self>, String> {
        let Some(password) = account.password.as_ref() else {
            return Ok(None);
        };
        let credentials = xjtu_login_core::Account::new(&account.username, password.0.clone())
            .map_err(|error| error.to_string())?;
        let degree = account.degree.clone();
        let ctx = AccountContext::builder(credentials)
            .on_challenge(move |challenge| std::future::ready(answer(&degree, challenge)))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| error.to_string())?;
        if let Some(expected) = account
            .student_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
        {
            ctx.check_student_number(expected)
                .map_err(|error| error.to_string())?;
        }
        Ok(Some(Self {
            ctx,
            // Launcher records the observed transport, not a user-forced policy.
            policy: AccessPolicy::Auto,
            postgraduate: account.degree == "postgraduate",
        }))
    }

    pub(crate) fn services(&self) -> Services {
        let services = self.ctx.services().policy(self.policy);
        if self.postgraduate {
            services.postgraduate()
        } else {
            services
        }
    }

    pub(crate) fn requester(&self) -> Requester {
        self.ctx.requester().policy(self.policy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_selects_one_matching_identity_and_never_sends_sms() {
        let choices =
            || Challenge::ChooseIdentity(vec!["本科生".into(), "研究生".into(), "研究生".into()]);
        assert!(matches!(
            answer("undergraduate", choices()),
            Answer::Identity(0)
        ));
        assert!(matches!(answer("postgraduate", choices()), Answer::Cancel));
        assert!(matches!(
            answer("undergraduate", Challenge::ConfirmSms { phone_hint: None }),
            Answer::Cancel
        ));
    }
}
