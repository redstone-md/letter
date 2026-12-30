//! What a file would allow, one line for each thing.

use letter_attention::AnswerWay;
use letter_work::{Access, OrganisationAccess};
use rust_i18n::t;

use crate::shared::phrase::colon;

pub fn access_words(access: &Access) -> String {
    match access {
        Access::Server => t!("data.access.server"),
        Access::Account(address) => t!("data.access.account", address = address),
        Access::SecurityMail => t!("data.access.security_mail"),
        Access::Module(name) => t!("data.access.module", name = name),
        Access::Pictures => t!("data.access.pictures"),
        Access::PicturesOf(address) => t!("data.access.pictures_of", address = address),
        Access::SignIn { microsoft, google } => {
            let names = [("Microsoft", microsoft), ("Google", google)];
            let names = names.into_iter().filter(|(_, id)| !id.is_empty());
            let names: Vec<_> = names.map(|(who, id)| format!("{who} {id}")).collect();
            t!("data.access.sign_in", names = names.join(", "))
        }
        Access::OwnAddress { account, pattern } => {
            t!(
                "data.access.own_address",
                account = account,
                pattern = pattern
            )
        }
        Access::Forwarder { account, address } => {
            t!(
                "data.access.forwarder",
                account = account,
                address = address
            )
        }
        Access::Signature { account, text } => {
            t!("data.access.signature", account = account, text = text)
        }
        Access::Organisation(organisation) => return organisation_words(organisation),
    }
    .into_owned()
}

fn organisation_words(organisation: &OrganisationAccess) -> String {
    let said = [
        (organisation.is_important, "data.access.important"),
        (organisation.may_wake, "data.access.may_wake"),
        (
            organisation.sends_infrastructure,
            "data.access.infrastructure",
        ),
    ];
    let said = said.into_iter().filter(|(is_said, _)| *is_said);
    let mut said: Vec<_> = said.map(|(_, key)| t!(key).into_owned()).collect();
    match (&organisation.panel, organisation.answer_way) {
        (Some(panel), _) => said.push(t!("data.access.panel", panel = panel).into_owned()),
        (None, None | Some(AnswerWay::Unknown)) => {}
        (None, Some(_)) => said.push(t!("data.access.answer_way").into_owned()),
    }
    if !organisation.joined_domains.is_empty() {
        let domains = organisation.joined_domains.join(", ");
        said.push(t!("data.access.joined", domains = domains).into_owned());
    }
    let name = if organisation.name.is_empty() || organisation.name == organisation.id {
        organisation.id.clone()
    } else {
        format!("{} ({})", organisation.name, organisation.id)
    };
    colon(name, said.join("; "))
}
